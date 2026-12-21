//! The originals of pictures written as WebP, held in kilna's trash (v0.260,
//! ADR 0155): each one in the space's own `originals/`, outside every folder
//! a person keeps, until it is let go or brought back.
//!
//! A record of this machine, as a file's path is: the bytes are on this
//! disk, so neither the holding nor its undoing is logged, merged or
//! exported. The trash screen lists them beside what was deleted.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::asset::{self, Repointed};
use crate::cloud::{self, queue, record};
use crate::error::{Error, Result};
use crate::file_index::{Stand, stand_of};

/// The folder of the space's own files the originals are held in.
pub const FOLDER: &str = "originals";

/// An original held, as the trash screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct HeldOriginal {
    pub id: String,
    /// Where it lay, whole, and where it goes back to.
    pub path: String,
    /// Its name there.
    pub name: String,
    #[ts(type = "number")]
    pub size: u64,
    /// The WebP written in its place, whole.
    pub webp: String,
    #[ts(type = "number")]
    pub webp_size: u64,
    /// The work whose folder it lay in, and its title then.
    pub work_id: Option<String>,
    pub title: Option<String>,
    pub converted_at: String,
    /// Whether it can go back now: it is held still, and its place is free.
    pub restorable: bool,
}

/// A picture written as WebP and its original moved aside, to be written
/// down.
pub struct Holding<'a> {
    pub id: &'a str,
    pub profile_id: &'a str,
    pub path: &'a Path,
    pub held: &'a Path,
    pub size: u64,
    pub webp: &'a Path,
    pub webp_stand: Stand,
    pub work_id: Option<&'a str>,
    pub title: Option<&'a str>,
    pub repointed: &'a Repointed,
    pub at: &'a str,
}

/// Where the space keeps its originals: beside its own `media/`.
pub fn folder_of(conn: &Connection) -> Result<PathBuf> {
    let media = crate::state::media_dir_of(conn)?;
    Ok(media
        .parent()
        .map_or_else(|| media.join(FOLDER), |space| space.join(FOLDER)))
}

/// The place an original is held at: its id, and the ending it had.
pub fn place_for(folder: &Path, id: &str, original: &Path) -> PathBuf {
    let ending = original
        .extension()
        .map(|ending| format!(".{}", ending.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    folder.join(format!("{id}{ending}"))
}

/// Write down an original held.
pub fn write(conn: &Connection, holding: &Holding<'_>) -> Result<()> {
    conn.execute(
        "INSERT INTO picture_original (id, profile_id, path, held, size, webp, webp_size,
                                       webp_modified, work_id, title, repointed, converted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            holding.id,
            holding.profile_id,
            holding.path.to_string_lossy(),
            holding.held.to_string_lossy(),
            i64::try_from(holding.size).unwrap_or(i64::MAX),
            holding.webp.to_string_lossy(),
            i64::try_from(holding.webp_stand.size).unwrap_or(i64::MAX),
            holding.webp_stand.modified,
            holding.work_id,
            holding.title,
            serde_json::to_string(holding.repointed)?,
            holding.at,
        ],
    )?;
    Ok(())
}

/// One original held, as it is written down.
struct Row {
    id: String,
    path: String,
    held: String,
    size: u64,
    webp: String,
    webp_size: u64,
    webp_modified: i64,
    work_id: Option<String>,
    title: Option<String>,
    repointed: String,
    converted_at: String,
}

const COLUMNS: &str = "id, path, held, size, webp, webp_size, webp_modified, work_id, title, \
                       repointed, converted_at";

fn of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    let size: i64 = row.get(3)?;
    let webp_size: i64 = row.get(5)?;
    Ok(Row {
        id: row.get(0)?,
        path: row.get(1)?,
        held: row.get(2)?,
        size: u64::try_from(size).unwrap_or_default(),
        webp: row.get(4)?,
        webp_size: u64::try_from(webp_size).unwrap_or_default(),
        webp_modified: row.get(6)?,
        work_id: row.get(7)?,
        title: row.get(8)?,
        repointed: row.get(9)?,
        converted_at: row.get(10)?,
    })
}

fn rows(conn: &Connection, profile_id: &str) -> Result<Vec<Row>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM picture_original WHERE profile_id = ?1
              ORDER BY converted_at DESC, rowid DESC"
        ))?
        .query_map(params![profile_id], of_row)?
        .collect::<rusqlite::Result<_>>()?)
}

fn row(conn: &Connection, profile_id: &str, id: &str) -> Result<Row> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM picture_original WHERE profile_id = ?1 AND id = ?2"),
        params![profile_id, id],
        of_row,
    )
    .optional()?
    .ok_or_else(|| Error::not_found("held original", id))
}

/// Whether `id` is an original held by the space `profile_id`.
pub fn holds(conn: &Connection, profile_id: &str, id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM picture_original WHERE profile_id = ?1 AND id = ?2",
            params![profile_id, id],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Every original the space holds, newest first.
pub fn list(conn: &Connection, profile_id: &str) -> Result<Vec<HeldOriginal>> {
    Ok(rows(conn, profile_id)?
        .into_iter()
        .map(|row| HeldOriginal {
            name: Path::new(&row.path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            restorable: Path::new(&row.held).is_file() && !Path::new(&row.path).exists(),
            id: row.id,
            path: row.path,
            size: row.size,
            webp: row.webp,
            webp_size: row.webp_size,
            work_id: row.work_id,
            title: row.title,
            converted_at: row.converted_at,
        })
        .collect())
}

/// The cloud's keys of the originals the space holds under the media
/// folder `root`. Until its WebP's copy replaces it, the cloud still holds
/// an original: what a work's tiles leave out, since the trash, not the
/// cloud alone, is where it waits.
pub fn keys_under(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
) -> Result<std::collections::HashSet<String>> {
    Ok(rows(conn, profile_id)?
        .into_iter()
        .filter_map(|row| cloud::place_of(root, "/", Path::new(&row.path)))
        .map(|placed| placed.key)
        .collect())
}

/// How many originals the space holds, and what they take.
pub fn tally(conn: &Connection, profile_id: &str) -> Result<(usize, u64)> {
    let (count, bytes): (i64, i64) = conn.query_row(
        "SELECT count(*), coalesce(sum(size), 0) FROM picture_original WHERE profile_id = ?1",
        params![profile_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok((
        usize::try_from(count).unwrap_or_default(),
        u64::try_from(bytes).unwrap_or_default(),
    ))
}

/// Put an original back where it lay, as it was before it was written as
/// WebP: the records point at it again, the WebP goes - while it stands as
/// it was written; one a person changed since stays beside it - and the
/// cloud is asked to hold it again in the WebP's place. The picture is not
/// written as WebP again: it is kept, as wanted.
///
/// Refused, with nothing moved, when the original is no longer held, when
/// something else has its place, or while the WebP is on its way to the
/// cloud.
pub fn restore(conn: &Connection, profile_id: &str, id: &str, at: &str) -> Result<()> {
    let row = row(conn, profile_id, id)?;
    let path = PathBuf::from(&row.path);
    let held = PathBuf::from(&row.held);
    let webp = PathBuf::from(&row.webp);
    if !held.is_file() {
        return Err(Error::refused("pictures.heldMissing").param("path", row.path.clone()));
    }
    if path.exists() {
        return Err(Error::refused("pictures.placeTaken").param("path", row.path.clone()));
    }
    let root = crate::folder::root(conn, profile_id)?.map(PathBuf::from);
    let places = root.as_deref().and_then(|root| {
        Some((
            cloud::place_of(root, "/", &webp)?,
            cloud::place_of(root, "/", &path)?,
        ))
    });
    if let Some((from, _)) = &places
        && queue::under_way(conn, profile_id, &from.written)?
    {
        return Err(Error::refused("pictures.underWay").param("path", row.webp.clone()));
    }
    let webp_stands = stand_of(&webp)
        .is_some_and(|stand| stand.size == row.webp_size && stand.modified == row.webp_modified);
    let repointed: Repointed = serde_json::from_str(&row.repointed)?;

    let done = crate::db::unit::atomically(conn, |conn| {
        asset::point_back(conn, &repointed, &path)?;
        conn.execute(
            "DELETE FROM picture_original WHERE id = ?1",
            params![row.id],
        )?;
        if let Some((from, to)) = &places {
            // A replacement not carried yet is called off: the cloud still
            // holds the original. One carried is asked back.
            let waiting: Vec<String> = queue::list(conn, profile_id)?
                .into_iter()
                .filter(|one| {
                    one.direction == queue::Direction::Replace
                        && cloud::key_of(&one.written) == from.key
                })
                .map(|one| one.id)
                .collect();
            for one in &waiting {
                queue::drop(conn, profile_id, one)?;
            }
            if waiting.is_empty()
                && webp_stands
                && record::get(conn, profile_id, &from.key)?.is_some()
            {
                queue::ask_replace(
                    conn,
                    profile_id,
                    &to.written,
                    &from.written,
                    row.size,
                    None,
                    at,
                )?;
            }
            if webp_stands {
                queue::repoint(conn, profile_id, &from.written, &to.written)?;
            }
        }
        crate::folder::move_file(&held, &path).map_err(|cause| {
            Error::refused("pictures.restoreFailed")
                .param("path", row.path.clone())
                .param("cause", cause)
        })?;
        if let Some(stand) = stand_of(&path) {
            remember(conn, profile_id, &path, stand, super::Kept::Restored)?;
        }
        Ok(())
    });
    if done.is_err() && path.is_file() && !held.exists() {
        // Moved, and then not written down: it goes back to be held.
        let _ = crate::folder::move_file(&path, &held);
    }
    done?;
    if webp_stands {
        let _ = std::fs::remove_file(&webp);
    }
    Ok(())
}

/// Let an original go for good: its bytes leave the disk.
pub fn purge(conn: &Connection, profile_id: &str, id: &str) -> Result<()> {
    let row = row(conn, profile_id, id)?;
    conn.execute(
        "DELETE FROM picture_original WHERE id = ?1",
        params![row.id],
    )?;
    let held = PathBuf::from(&row.held);
    crate::db::unit::after_commit(conn, move |_| match std::fs::remove_file(&held) {
        Ok(()) => {}
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
        Err(cause) => crate::log::warn(
            "pictures",
            &format!("could not remove {}: {cause}", held.display()),
        ),
    });
    Ok(())
}

/// Let every original of the space go. How many went.
pub fn empty(conn: &Connection, profile_id: &str) -> Result<usize> {
    let ids: Vec<String> = rows(conn, profile_id)?
        .into_iter()
        .map(|row| row.id)
        .collect();
    for id in &ids {
        purge(conn, profile_id, id)?;
    }
    Ok(ids.len())
}

/// Finish what a holding left half done when kilna stopped: written down,
/// and the original still where it lay beside its WebP. It is held now.
pub fn finish_holding(conn: &Connection, profile_id: &str) -> Result<usize> {
    let mut finished = 0;
    for row in rows(conn, profile_id)? {
        let path = Path::new(&row.path);
        let held = Path::new(&row.held);
        if !held.exists() && path.is_file() && crate::folder::move_file(path, held).is_ok() {
            finished += 1;
        }
    }
    Ok(finished)
}

/// Remember a picture the space keeps as it is, and why, while it stands
/// as it stands now.
pub fn remember(
    conn: &Connection,
    profile_id: &str,
    path: &Path,
    stand: Stand,
    why: super::Kept,
) -> Result<()> {
    conn.execute(
        "INSERT INTO picture_kept (profile_id, path, size, modified, why)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (profile_id, path) DO UPDATE
            SET size = excluded.size, modified = excluded.modified, why = excluded.why",
        params![
            profile_id,
            path.to_string_lossy(),
            i64::try_from(stand.size).unwrap_or(i64::MAX),
            stand.modified,
            why.as_str()
        ],
    )?;
    Ok(())
}

/// The pictures the space keeps as they are, by their whole paths, with how
/// each stood when it was looked at.
pub fn kept(
    conn: &Connection,
    profile_id: &str,
) -> Result<std::collections::HashMap<String, Stand>> {
    Ok(conn
        .prepare("SELECT path, size, modified FROM picture_kept WHERE profile_id = ?1")?
        .query_map(params![profile_id], |row| {
            let size: i64 = row.get(1)?;
            Ok((
                row.get::<_, String>(0)?,
                Stand {
                    size: u64::try_from(size).unwrap_or_default(),
                    modified: row.get(2)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?)
}
