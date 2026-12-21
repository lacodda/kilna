//! What a work's tiles say of the cloud (v0.193, ADR 0113, task 3203): for
//! each file the cloud holds under the work's folder, how it stands - up,
//! changed since, or only there - and, for one only there, the picture kept
//! of it, so that it keeps its place among the work's files.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{Standing, local_of, place_of, record};
use crate::error::Result;
use crate::file_index::stand_of;
use crate::folder::{self, FolderState};
use crate::profile::config::ProfileConfig;
use crate::work::Work;

/// How one file of a work stands with the cloud.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct CloudMark {
    /// Where it is on the disk, or would be - what the window matches its
    /// tiles by.
    pub path: String,
    /// Where it is inside the work's folder, `/` between the steps.
    pub relative: String,
    #[ts(type = "number")]
    pub size: u64,
    pub standing: Standing,
    /// The picture kept of it when its place was freed, whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub preview: Option<String>,
}

/// What a work's tiles say of the cloud.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct WorkCloud {
    /// Whether the space keeps its files in a cloud at all: the tiles offer
    /// to send a file only then.
    pub on: bool,
    pub marks: Vec<CloudMark>,
}

/// The name a freed file's picture is kept under, in the space's own files:
/// one per file, whatever it is called, so a freed file freed again keeps
/// one picture.
pub fn preview_name(key: &str) -> String {
    let digest = Sha256::digest(key.as_bytes());
    let short: String = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("cloud/{short}.jpg")
}

/// Where a preview `name` is, in the space's own files `media`.
pub fn preview_path(media: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(media.to_path_buf(), |path, step| path.join(step))
}

/// How the files the cloud holds under `work`'s folder stand. `media` is
/// the space's own files, where the pictures of freed files are kept.
pub fn of_work(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    media: &Path,
) -> Result<WorkCloud> {
    let mut cloud = WorkCloud {
        on: config.files().cloud.place().is_some(),
        ..WorkCloud::default()
    };
    let located = folder::locate(conn, config, work)?;
    let (Some(root), Some(path)) = (
        folder::root(conn, &work.profile_id)?,
        located
            .path
            .as_deref()
            .filter(|_| matches!(located.state, FolderState::Found | FolderState::Absent)),
    ) else {
        return Ok(cloud);
    };
    let root = PathBuf::from(root);
    let Some(at) = place_of(&root, "/", Path::new(path)) else {
        return Ok(cloud);
    };
    let depth = at.written.split('/').count();
    let named = folder::named_prefix(conn, config, work);
    let hidden = config.files().hidden;
    let held = crate::as_webp::held::keys_under(conn, &work.profile_id, &root)?;
    for known in record::under(conn, &work.profile_id, &at.key)? {
        let name = known.written.rsplit('/').next().unwrap_or_default();
        if held.contains(&known.key)
            || crate::profile::config::is_hidden(name, &hidden)
            || named
                .as_deref()
                .is_some_and(|prefix| !folder::is_named_after(name, prefix))
        {
            continue;
        }
        let local = local_of(&root, &known.written);
        let Some(standing) = record::standing(Some(&known), stand_of(&local)) else {
            continue;
        };
        let relative = known
            .written
            .split('/')
            .skip(depth)
            .collect::<Vec<_>>()
            .join("/");
        cloud.marks.push(CloudMark {
            path: local.to_string_lossy().into_owned(),
            relative,
            size: known.size,
            standing,
            preview: known
                .preview
                .as_deref()
                .map(|name| preview_path(media, name))
                .filter(|path| path.is_file())
                .map(|path| path.to_string_lossy().into_owned()),
        });
    }
    Ok(cloud)
}

/// What the cloud holds of a space outside the folders of its works
/// (v0.262).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct OutsideWorks {
    /// Whether the space keeps its files in a cloud at all.
    pub on: bool,
    /// Whether the space has its media folder on this machine: without one
    /// no work's folder can be told, and nothing is said to lie outside.
    pub root: bool,
    /// Each file as a work's tile marks it, `relative` its steps below the
    /// media folder; sorted by them.
    pub marks: Vec<CloudMark>,
}

/// The files the cloud holds of the space `profile_id` that lie in no
/// work's folder (v0.262): the space's own folders - pictures shared by
/// many works, fonts, covers and shorts a tool keeps - which no work's
/// tiles show. Taking stock records them like any other; until v0.262 no
/// screen said they were there. Every work's folder is placed to tell
/// them apart: on a large space, a moment.
pub fn outside_works(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    media: &Path,
) -> Result<OutsideWorks> {
    let mut outside = OutsideWorks {
        on: config.files().cloud.place().is_some(),
        ..OutsideWorks::default()
    };
    let Some(root) = folder::root(conn, profile_id)?
        .map(PathBuf::from)
        .filter(|root| root.is_dir())
    else {
        return Ok(outside);
    };
    outside.root = true;
    // The works' folders as keys, each with the step after it, so that
    // `audios/a` does not take in `audios/ab`.
    let mut folders: Vec<String> = Vec::new();
    for work in crate::work::list(conn, profile_id, &crate::work::WorkFilter::default())? {
        let placed = folder::place(conn, config, &work)?;
        if let Some(at) = placed
            .path
            .as_deref()
            .and_then(|path| place_of(&root, "/", Path::new(path)))
            .filter(|at| !at.key.is_empty())
        {
            folders.push(format!("{}/", at.key));
        }
    }
    let hidden = config.files().hidden;
    let held = crate::as_webp::held::keys_under(conn, profile_id, &root)?;
    for known in record::all(conn, profile_id)? {
        if super::copies::is_own(&known.written)
            || held.contains(&known.key)
            || folders
                .iter()
                .any(|one| known.key.starts_with(one.as_str()))
            || known
                .written
                .split('/')
                .any(|step| crate::profile::config::is_hidden(step, &hidden))
        {
            continue;
        }
        let local = local_of(&root, &known.written);
        let Some(standing) = record::standing(Some(&known), stand_of(&local)) else {
            continue;
        };
        outside.marks.push(CloudMark {
            path: local.to_string_lossy().into_owned(),
            relative: known.written.clone(),
            size: known.size,
            standing,
            preview: known
                .preview
                .as_deref()
                .map(|name| preview_path(media, name))
                .filter(|path| path.is_file())
                .map(|path| path.to_string_lossy().into_owned()),
        });
    }
    outside
        .marks
        .sort_by_cached_key(|mark| mark.relative.to_lowercase());
    Ok(outside)
}
