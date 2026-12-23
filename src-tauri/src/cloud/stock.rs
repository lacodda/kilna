//! What the cloud already holds, taken without sending a byte (v0.193, ADR
//! 0113, task 3202).
//!
//! The cloud folder is listed whole, and each file in it is matched with the
//! disk by its steps and its size: the same on both is up, and is marked so
//! without going up again; one the disk does not have lives only there; one
//! of another size here is marked changed. What this machine thought was
//! there and the listing no longer shows is forgotten, with the pictures
//! kept of it - and said, when the disk does not have it either.
//!
//! A copy that waits for a move to bring it to the steps its file has now
//! (v0.257) is that file's: it is matched with the file where the disk has
//! it, and stays known where it is in the cloud.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use super::{Placed, key_of, local_of};
use super::{pictures, record};
use crate::error::Result;
use crate::file_index::stand_of;
use crate::plugin::storage::{Entry, remote_path};

/// What taking stock found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Stock {
    /// Files here and there, the same: marked up.
    pub matched: usize,
    /// Files only there.
    pub only_there: usize,
    /// Files there and here, of another size here: marked changed.
    pub changed: Vec<String>,
    /// Files this machine thought were there, gone from the cloud and not
    /// on the disk: nowhere now. Their steps below the media folder.
    pub lost: Vec<String>,
    /// Folders there that held nothing and are not on the disk, taken away
    /// (v1.25) - by a plugin that offers it.
    pub tidied: usize,
}

/// Take what the listing `entries` of the cloud folder `folder` holds, for
/// the media folder `root`. `media` is the space's own files, where the
/// pictures of files in the cloud are kept.
pub fn take(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
    media: &Path,
    folder: &str,
    entries: &[Entry],
    at: &str,
) -> Result<Stock> {
    let folder = remote_path(folder);
    let below = format!("{}/", folder.trim_end_matches('/'));
    let mut stock = Stock::default();
    let mut seen = BTreeSet::new();
    let known = record::all(conn, profile_id)?;
    let away: HashMap<String, (String, String)> = known
        .iter()
        .filter(|one| remote_path(&one.remote) != remote_path(&format!("{below}{}", one.written)))
        .map(|one| {
            (
                remote_path(&one.remote),
                (one.key.clone(), one.written.clone()),
            )
        })
        .collect();
    for entry in entries.iter().filter(|entry| !entry.folder) {
        let remote = remote_path(&entry.path);
        let Some(written) = remote.strip_prefix(&below) else {
            continue;
        };
        // The space's own corner - its copies - is no file of a work's.
        if super::copies::is_own(written) {
            continue;
        }
        let size = entry.size.unwrap_or(0);
        let placed = match away.get(&remote) {
            Some((key, written)) => Placed {
                key: key.clone(),
                written: written.clone(),
                remote: remote.clone(),
            },
            None => Placed {
                key: key_of(written),
                written: written.to_owned(),
                remote: remote.clone(),
            },
        };
        seen.insert(placed.key.clone());
        match stand_of(&local_of(root, &placed.written)) {
            Some(stand) if stand.size == size => {
                record::up(conn, profile_id, &placed, stand, at)?;
                stock.matched += 1;
            }
            Some(_) => {
                record::found(conn, profile_id, &placed, size, true, at)?;
                stock.changed.push(placed.written);
            }
            None => {
                record::found(conn, profile_id, &placed, size, false, at)?;
                stock.only_there += 1;
            }
        }
    }
    for known in known {
        if seen.contains(&known.key) {
            continue;
        }
        record::forget(conn, profile_id, &known.key)?;
        pictures::forget(media, &known.key);
        // The picture kept of a file moved on the disk keeps the name it was
        // given at its old steps.
        if let Some(name) = known.preview.as_deref() {
            let _ = std::fs::remove_file(super::marks::preview_path(media, name));
        }
        if stand_of(&local_of(root, &known.written)).is_none() {
            stock.lost.push(known.written);
        }
    }
    Ok(stock)
}
