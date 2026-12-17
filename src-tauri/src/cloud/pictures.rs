//! The pictures of files only the cloud holds (v0.221, ADR 0122).
//!
//! A picture or a video kilna freed keeps the picture the window drew of it
//! as it left. One found only in the cloud - sent from another machine, or
//! there before the space was - had none, and was drawn by its kind: an
//! archive of a few thousand files became a few thousand cloud icons. A
//! storage plugin that offers `picture` gives the one its service keeps,
//! without the file: a small one for the tile, a large one to look at. This
//! is which files the cloud is asked about, in what order, and where what it
//! answers is kept.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::local_of;
use super::marks::{preview_name, preview_path};
use super::record::{self, CloudFile};
use crate::error::Result;
use crate::file_index::stand_of;
use crate::media_kind::{MediaKind, by_name};

/// How many large pictures are kept, the newest looked at: a large one is
/// asked for again in a second, and a channel's archive looked through
/// whole would otherwise stay on the disk whole.
pub const LARGE_KEPT: usize = 200;

/// Whether the cloud may keep a picture of the file at `written`: a picture
/// or a video. A sound or a text has none, and is not asked about.
pub fn may_have_one(written: &str) -> bool {
    let name = written.rsplit('/').next().unwrap_or(written);
    matches!(by_name(name), MediaKind::Image | MediaKind::Video)
}

/// Whether the cloud is to be asked for the picture of `known`: a picture or
/// a video with none kept, never asked about, and only in the cloud - the
/// disk under `root` has no file in its place, so there is nothing here to
/// draw it from.
pub fn wants(known: &CloudFile, root: &Path) -> bool {
    known.preview.is_none()
        && known.pictured_at.is_none()
        && may_have_one(&known.written)
        && stand_of(&local_of(root, &known.written)).is_none()
}

/// The keys of the files the cloud is to be asked about, in the order of
/// their steps: a work's files together, and its folders in their order.
pub fn wanted(conn: &Connection, profile_id: &str, root: &Path) -> Result<Vec<String>> {
    Ok(record::unpictured(conn, profile_id)?
        .into_iter()
        .filter(|known| wants(known, root))
        .map(|known| known.key)
        .collect())
}

/// The record of `key` while the cloud is still to be asked about it -
/// none once it has a picture, was asked, or is on the disk again.
pub fn still_wanted(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
    key: &str,
) -> Result<Option<CloudFile>> {
    Ok(record::get(conn, profile_id, key)?.filter(|known| wants(known, root)))
}

/// Where the small picture of `key` is kept, in the space's own files
/// `media`: under the name of the picture of a freed file, so a file has
/// one picture whichever way it came.
pub fn small_path(media: &Path, key: &str) -> PathBuf {
    preview_path(media, &preview_name(key))
}

/// The cloud answered about `key`: with its small picture, kept at
/// [`small_path`], or with none. Either way it is not asked again until the
/// file there changes.
pub fn answered(
    conn: &Connection,
    profile_id: &str,
    key: &str,
    pictured: bool,
    at: &str,
) -> Result<()> {
    let name = pictured.then(|| preview_name(key));
    record::pictured(conn, profile_id, key, name.as_deref(), at)
}

/// Where the large picture of `key` is kept, the one the viewer shows.
pub fn large_path(media: &Path, key: &str) -> PathBuf {
    let name = preview_name(key);
    let file = name.rsplit('/').next().unwrap_or(&name);
    media.join("cloud").join("large").join(file)
}

/// Keep the [`LARGE_KEPT`] large pictures last written in `media`, and let
/// the older ones go: any of them is asked for again when it is looked at.
pub fn prune_large(media: &Path) {
    let dir = media.join("cloud").join("large");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut kept: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let written = entry.metadata().ok()?.modified().ok()?;
            Some((written, entry.path()))
        })
        .collect();
    if kept.len() <= LARGE_KEPT {
        return;
    }
    kept.sort_by_key(|written| std::cmp::Reverse(written.0));
    for (_, path) in kept.into_iter().skip(LARGE_KEPT) {
        let _ = std::fs::remove_file(path);
    }
}

/// Let go of the pictures kept of `key`, small and large: the cloud no
/// longer holds the file.
pub fn forget(media: &Path, key: &str) {
    let _ = std::fs::remove_file(small_path(media, key));
    let _ = std::fs::remove_file(large_path(media, key));
}
