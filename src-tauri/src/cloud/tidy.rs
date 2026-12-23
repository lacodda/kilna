//! Folders the cloud is left with that hold nothing (v1.25, ADR 0183, wish
//! 10638).
//!
//! A copy that follows its file to other steps leaves its folder behind, and
//! the cloud is to read like the disk without kilna: a plugin that offers
//! `prune` takes away the folder, and each one over it, that the move left
//! empty. Folders emptied before there was a `prune` go when the cloud is
//! read whole - only the ones the disk does not have.

use std::collections::BTreeSet;
use std::path::Path;

use super::carry::{Following, Job};
use super::{Cloud, local_of};
use crate::error::Result;
use crate::plugin::storage::{Entry, asking, remote_path};

/// The folder a path in the cloud is in.
fn folder_of(remote: &str) -> &str {
    remote.rfind('/').map_or("", |cut| &remote[..cut])
}

/// Take away what the transfer `job`, carried, left empty: the folder its
/// copy was in, when that is not where the copy is now. How many went.
pub fn after(cloud: &dyn Cloud, job: &Job, following: &mut Following<'_>) -> Result<usize> {
    let Some(left) = job.from.as_deref().map(folder_of) else {
        return Ok(0);
    };
    let below = format!("{}/", job.folder.trim_end_matches('/'));
    let still_used = format!("{}/", folder_of(&job.placed.remote)).starts_with(&format!("{left}/"));
    if still_used || !left.starts_with(&below) {
        return Ok(0);
    }
    cloud.prune(left, &job.folder, following.run(asking()))
}

/// Take away every folder of the listing `entries` that holds nothing and
/// that the disk under `root` does not have, nor any over it that the disk
/// has. How many went; a folder that would not go stays, said in the log.
pub fn left(
    cloud: &dyn Cloud,
    root: &Path,
    folder: &str,
    entries: &[Entry],
    following: &mut Following<'_>,
) -> usize {
    let folder = remote_path(folder);
    let below = format!("{}/", folder.trim_end_matches('/'));
    let paths: Vec<(String, bool)> = entries
        .iter()
        .map(|entry| (remote_path(&entry.path), entry.folder))
        .collect();
    let holding: BTreeSet<&str> = paths.iter().map(|(path, _)| folder_of(path)).collect();
    let mut tidied = 0;
    for (path, _) in paths
        .iter()
        .filter(|(path, is_folder)| *is_folder && !holding.contains(path.as_str()))
    {
        let Some(written) = path.strip_prefix(&below) else {
            continue;
        };
        if super::copies::is_own(written) || local_of(root, written).exists() {
            continue;
        }
        let mut above = folder_of(path);
        while above.len() > folder.len()
            && !above
                .strip_prefix(&below)
                .is_some_and(|written| local_of(root, written).exists())
        {
            above = folder_of(above);
        }
        match cloud.prune(path, above, following.run(asking())) {
            Ok(count) => tidied += count,
            Err(cause) => {
                crate::log::warn("cloud", &format!("an empty folder stays: {cause}"));
            }
        }
    }
    tidied
}
