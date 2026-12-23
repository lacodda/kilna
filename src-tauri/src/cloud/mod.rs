//! A space's files in a cloud (v0.193, ADR 0113).
//!
//! A file under the media folder goes to the same steps under the space's
//! cloud folder, so the cloud reads like the disk. What this machine knows
//! to be up there is kept in [`record`]; what waits to go up or come down,
//! one at a time, in [`queue`]; and one transfer is carried by [`carry`],
//! through whatever keeps the cloud - a storage plugin, or a folder of a
//! test's own.

pub mod carry;
pub mod copies;
pub mod due;
pub mod follow;
pub mod marks;
pub mod pictures;
pub mod place;
pub mod queue;
pub mod record;
pub mod send_new;
pub mod stall;
pub mod stock;
pub mod storage;
pub mod tidy;

#[cfg(test)]
mod tests;

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::plugin::Run;
use crate::plugin::storage::{Entry, Keeper, remote_path};

/// What keeps a space's files in a cloud: the five things the storage
/// protocol asks, and a move (v0.257) and a tidying of empty folders (v1.25)
/// of one that offers them. A storage
/// plugin is one; a folder on the disk is another, for a test.
pub trait Cloud {
    fn put(&self, local: &Path, remote: &str, size: u64, run: Run<'_>) -> Result<Entry>;
    fn get(&self, remote: &str, local: &Path, size: u64, run: Run<'_>) -> Result<()>;
    fn list(&self, remote: &str, run: Run<'_>) -> Result<Vec<Entry>>;
    fn stat(&self, remote: &str, run: Run<'_>) -> Result<Option<Entry>>;
    fn remove(&self, remote: &str, run: Run<'_>) -> Result<()>;
    fn move_file(&self, from: &str, to: &str, size: u64, run: Run<'_>) -> Result<Entry>;
    fn prune(&self, folder: &str, above: &str, run: Run<'_>) -> Result<usize>;
}

impl Cloud for Keeper<'_> {
    fn put(&self, local: &Path, remote: &str, size: u64, run: Run<'_>) -> Result<Entry> {
        Keeper::put(self, local, remote, size, run)
    }
    fn get(&self, remote: &str, local: &Path, size: u64, run: Run<'_>) -> Result<()> {
        Keeper::get(self, remote, local, size, run)
    }
    fn list(&self, remote: &str, run: Run<'_>) -> Result<Vec<Entry>> {
        Keeper::list(self, remote, run)
    }
    fn stat(&self, remote: &str, run: Run<'_>) -> Result<Option<Entry>> {
        Keeper::stat(self, remote, run)
    }
    fn remove(&self, remote: &str, run: Run<'_>) -> Result<()> {
        Keeper::remove(self, remote, run)
    }
    fn move_file(&self, from: &str, to: &str, size: u64, run: Run<'_>) -> Result<Entry> {
        Keeper::move_file(self, from, to, size, run)
    }
    fn prune(&self, folder: &str, above: &str, run: Run<'_>) -> Result<usize> {
        Keeper::prune(self, folder, above, run)
    }
}

/// Where a file of the disk is in the cloud, and how it is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// Its steps below the media folder, `/` between them, in one case on
    /// Windows: what a file on the disk is matched by.
    pub key: String,
    /// The same steps as the disk writes them.
    pub written: String,
    /// Its whole path in the cloud.
    pub remote: String,
}

/// How a file stands with the cloud, as the Files tab marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CloudStanding")]
pub enum Standing {
    /// Here and there, the same.
    Up,
    /// There, but the file here has changed since it went up.
    Changed,
    /// Only there: its place here was freed.
    OnlyThere,
}

/// The steps of `path` as the disk writes them, from its top.
fn written_steps(path: &Path) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for part in path.components() {
        match part {
            Component::Prefix(prefix) => out.push(
                prefix
                    .as_os_str()
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_owned(),
            ),
            Component::Normal(name) => out.push(name.to_string_lossy().into_owned()),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir => return None,
        }
    }
    Some(out)
}

/// Where `path` goes in the cloud folder `folder`, when it lies under the
/// media folder `root`; a file elsewhere has no steps below it, and no place
/// in the cloud.
pub fn place_of(root: &Path, folder: &str, path: &Path) -> Option<Placed> {
    let root_steps = crate::folder::steps_of_path(root)?;
    let steps = crate::folder::steps_of_path(path)?;
    if root_steps.is_empty()
        || steps.len() <= root_steps.len()
        || steps[..root_steps.len()] != root_steps[..]
    {
        return None;
    }
    let written = written_steps(path)?;
    let below = &written[written.len() - (steps.len() - root_steps.len())..];
    let written = below.join("/");
    Some(Placed {
        key: steps[root_steps.len()..].join("/"),
        remote: remote_path(&format!("{folder}/{written}")),
        written,
    })
}

/// The key a file's written steps are matched by: in one case on Windows,
/// as the disk compares names.
pub fn key_of(written: &str) -> String {
    let steps = written.split('/').filter(|step| !step.is_empty());
    if cfg!(windows) {
        steps.map(str::to_lowercase).collect::<Vec<_>>().join("/")
    } else {
        steps.collect::<Vec<_>>().join("/")
    }
}

/// The file on the disk a record's written steps name, under `root`.
pub fn local_of(root: &Path, written: &str) -> PathBuf {
    written
        .split('/')
        .filter(|step| !step.is_empty())
        .fold(root.to_path_buf(), |path, step| path.join(step))
}

/// Every file under the media folder `root` the space lists - what the
/// system keeps in a folder and what the space hides left out - at any
/// depth, with how it stands: what *Send everything* reads (task 3204).
/// No bound on the count or the depth: a year of a channel is thousands of
/// files, and a file the walk stopped short of would never go up.
pub fn files_under(root: &Path, hidden: &[String]) -> Vec<(PathBuf, crate::file_index::Stand)> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if crate::folder::is_the_systems(&name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && !crate::profile::config::is_hidden(&name, hidden)
                && let Some(stand) = crate::file_index::stand_of(&path)
            {
                found.push((path, stand));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}
