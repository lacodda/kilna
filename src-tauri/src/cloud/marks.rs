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
