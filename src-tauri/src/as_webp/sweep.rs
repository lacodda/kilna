//! Which pictures of a space are written as WebP, and writing one in its
//! place (v0.260, ADR 0155).
//!
//! Only the pictures of a work that has gone out, and stayed out a while:
//! while a work is made, its pictures are read by other programs by their
//! names - a video editor's timeline, a montage script, a 3D scene - and a
//! picture renamed under them would be a picture gone. Of those, only what
//! the work's Files tab lists in its folder, and never what the work wears,
//! was tried for it, is finished as, or what its kind's rule could take for
//! the finished file. A picture with a second name on the disk - a hard
//! link another work shares - is left whole, and so is one the space has
//! looked at already and kept as it is.
//!
//! Written, a picture is read off the disk and made into a WebP away from
//! the space ([`prepare`]); then, the space held, the WebP takes a free name
//! beside it, what named the original names the WebP, what the cloud holds
//! of it is asked to follow, and the original is moved aside to wait in
//! kilna's trash ([`settle`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;

use super::{Kept, Made, held};
use crate::asset::{self, Repointed};
use crate::cloud::{self, queue, record};
use crate::error::{Error, Result};
use crate::file_index::{Stand, stand_of};
use crate::profile::config::ProfileConfig;
use crate::work::Work;
use crate::work_files::{FileRole, Lies};

/// How many days a work stays out before its pictures are written as WebP:
/// the days a release is mended in - a thumbnail swapped, a cut rendered
/// again - from the pictures it was made of.
pub const AFTER_OUT_DAYS: i64 = 14;

/// A picture that may be written as WebP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub stand: Stand,
    pub work_id: String,
    pub title: String,
}

/// A work's pictures, as the sweep reads them.
#[derive(Debug, Default)]
pub struct WorkPictures {
    /// Out long enough: written as WebP now.
    pub ready: Vec<Candidate>,
    /// Would be, once the work has been out long enough.
    pub waiting: Vec<Candidate>,
}

/// A count of pictures and what they take.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "PictureTally")]
pub struct Tally {
    pub pictures: usize,
    #[ts(type = "number")]
    pub bytes: u64,
}

impl Tally {
    pub fn of(candidates: &[Candidate]) -> Self {
        Self {
            pictures: candidates.len(),
            bytes: candidates.iter().map(|one| one.stand.size).sum(),
        }
    }
}

/// The pictures of `work` that may be written as WebP on `today`
/// (`YYYY-MM-DD`), leaving out what the space keeps as it is (`kept`, by
/// whole path).
pub fn of_work(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    today: &str,
    kept: &HashMap<String, Stand>,
) -> Result<WorkPictures> {
    let rule = config
        .work_kinds
        .iter()
        .find(|kind| kind.key == work.kind)
        .and_then(|kind| kind.file.clone());
    let listed = crate::work_files::of_work(conn, config, work)?;
    let mut found = Vec::new();
    for file in listed.files {
        if file.lies != Lies::Folder || file.missing || !file.also.is_empty() {
            continue;
        }
        let path = PathBuf::from(&file.path);
        if !super::converts(&path) {
            continue;
        }
        if file.roles.iter().any(|role| {
            matches!(
                role,
                FileRole::Cover | FileRole::Candidate | FileRole::Finished
            )
        }) {
            continue;
        }
        // What the window wears and draws from, and the channel's mark.
        if file.asset.as_ref().is_some_and(|asset| {
            [asset::COVER, asset::CANDIDATE, asset::INLINE].contains(&asset.kind.as_str())
                || asset.canon_fact_id.is_some()
        }) {
            continue;
        }
        // A file the kind's rule takes could become the finished file once
        // another is renamed.
        if let (Some(rule), Some(relative)) = (rule.as_deref(), file.relative.as_deref())
            && crate::folder::rule_takes(rule, relative)
        {
            continue;
        }
        let Some(stand) = stand_of(&path) else {
            continue;
        };
        if kept.get(&file.path) == Some(&stand) {
            continue;
        }
        if crate::file_index::names(&path).is_some_and(|names| names > 1) {
            continue;
        }
        found.push(Candidate {
            path,
            stand,
            work_id: work.id.clone(),
            title: work.title.clone(),
        });
    }
    if found.is_empty() {
        return Ok(WorkPictures::default());
    }
    let out = !crate::cloud::storage::holds_back(conn, config, work)?
        && crate::cloud::storage::last_out(conn, config, work)?
            .is_some_and(|out| crate::cloud::storage::days_since(&out, today) >= AFTER_OUT_DAYS);
    Ok(if out {
        WorkPictures {
            ready: found,
            waiting: Vec::new(),
        }
    } else {
        WorkPictures {
            ready: Vec::new(),
            waiting: found,
        }
    })
}

/// A picture read and made into a WebP, away from the space.
#[derive(Debug)]
pub enum Prepared {
    Made(Made),
    Kept(Kept),
    /// Not as it stood when it was found: written since, or gone.
    Changed,
}

/// Read the picture and make its WebP. Slow - seconds for a large one - and
/// done with the space let go.
pub fn prepare(candidate: &Candidate) -> Result<Prepared> {
    if stand_of(&candidate.path) != Some(candidate.stand) {
        return Ok(Prepared::Changed);
    }
    let original = match std::fs::read(&candidate.path) {
        Ok(original) => original,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Prepared::Changed);
        }
        Err(cause) => return Err(cause.into()),
    };
    Ok(match super::webp_of_bytes(&original) {
        Ok(made) => Prepared::Made(made),
        Err(kept) => Prepared::Kept(kept),
    })
}

/// What settling a picture did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settled {
    /// Written as WebP at `webp`; `freed` is what the disk got back once its
    /// original is let go.
    Written { webp: PathBuf, freed: u64 },
    /// Kept as it is, and remembered so.
    Kept(Kept),
    /// Changed since it was read, or on its way to the cloud: looked at
    /// again on the next round.
    Later,
}

/// Where the space is, for settling a picture.
pub struct Place<'a> {
    pub profile_id: &'a str,
    /// The space's media folder on this machine.
    pub root: Option<&'a Path>,
    /// Whether the space keeps its files in a cloud.
    pub cloud: bool,
    /// Where the space holds its originals.
    pub holding: &'a Path,
    pub at: &'a str,
}

/// Put a prepared picture in its place: written down as kept, or written as
/// WebP with everything that named the original following it, and the
/// original moved aside to be held. Nothing is left half done: a step that
/// fails takes back the ones before it.
pub fn settle(
    conn: &Connection,
    place: &Place<'_>,
    candidate: &Candidate,
    prepared: Prepared,
) -> Result<Settled> {
    let path = candidate.path.as_path();
    if stand_of(path) != Some(candidate.stand) {
        return Ok(Settled::Later);
    }
    let made = match prepared {
        Prepared::Changed => return Ok(Settled::Later),
        Prepared::Kept(kept) => {
            held::remember(conn, place.profile_id, path, candidate.stand, kept)?;
            return Ok(Settled::Kept(kept));
        }
        Prepared::Made(made) => made,
    };
    let placed = place.root.and_then(|root| cloud::place_of(root, "/", path));
    if let Some(placed) = &placed
        && queue::under_way(conn, place.profile_id, &placed.written)?
    {
        return Ok(Settled::Later);
    }

    let dir = path
        .parent()
        .ok_or_else(|| Error::Internal("a picture with no folder".into()))?;
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let webp = crate::folder::free_name(dir, &format!("{stem}.webp"));
    write_beside(&webp, &made.bytes, candidate.stand)?;
    let Some(webp_stand) = stand_of(&webp) else {
        return Err(Error::Internal("a WebP written is not there".into()));
    };

    let id = uuid::Uuid::new_v4().to_string();
    let held_at = held::place_for(place.holding, &id, path);
    let written = crate::db::unit::atomically(conn, |conn| {
        let repointed = asset::repoint_file_recorded(conn, path, &webp)?;
        if let (Some(root), Some(from)) = (place.root, placed.as_ref())
            && let Some(to) = cloud::place_of(root, "/", &webp)
        {
            queue::repoint(conn, place.profile_id, &from.written, &to.written)?;
            if place.cloud && record::get(conn, place.profile_id, &from.key)?.is_some() {
                queue::ask_replace(
                    conn,
                    place.profile_id,
                    &to.written,
                    &from.written,
                    webp_stand.size,
                    None,
                    place.at,
                )?;
            }
        }
        held::write(
            conn,
            &held::Holding {
                id: &id,
                profile_id: place.profile_id,
                path,
                held: &held_at,
                size: candidate.stand.size,
                webp: &webp,
                webp_stand,
                work_id: Some(&candidate.work_id),
                title: Some(&candidate.title),
                repointed: &repointed,
                at: place.at,
            },
        )?;
        Ok(repointed)
    });
    let repointed = match written {
        Ok(repointed) => repointed,
        Err(error) => {
            let _ = std::fs::remove_file(&webp);
            return Err(error);
        }
    };
    if let Err(cause) = crate::folder::move_file(path, &held_at) {
        take_back(conn, place, &id, path, &webp, &repointed);
        let _ = std::fs::remove_file(&webp);
        return Err(Error::refused("pictures.holdFailed")
            .param("path", path.to_string_lossy().into_owned())
            .param("cause", cause));
    }
    crate::thumb::warm(&webp);
    Ok(Settled::Written {
        freed: candidate.stand.size.saturating_sub(webp_stand.size),
        webp,
    })
}

/// Write the WebP beside the original under a name of its own, whole or
/// not at all, dated as the original was: the picture was made then, and a
/// list in the order of the days keeps it where it stood.
fn write_beside(webp: &Path, bytes: &[u8], stand: Stand) -> Result<()> {
    let mut part = webp.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let written = (|| -> std::io::Result<()> {
        std::fs::write(&part, bytes)?;
        let made = std::time::UNIX_EPOCH
            + std::time::Duration::from_nanos(u64::try_from(stand.modified).unwrap_or_default());
        std::fs::File::options()
            .write(true)
            .open(&part)?
            .set_modified(made)?;
        std::fs::rename(&part, webp)
    })();
    if let Err(cause) = written {
        let _ = std::fs::remove_file(&part);
        return Err(cause.into());
    }
    Ok(())
}

/// Undo what [`settle`] wrote down, when the original could not be moved
/// aside: the records name it again, and the cloud is asked nothing.
fn take_back(
    conn: &Connection,
    place: &Place<'_>,
    id: &str,
    path: &Path,
    webp: &Path,
    repointed: &Repointed,
) {
    let undone = crate::db::unit::atomically(conn, |conn| {
        asset::point_back(conn, repointed, path)?;
        conn.execute(
            "DELETE FROM picture_original WHERE id = ?1",
            rusqlite::params![id],
        )?;
        if let Some(root) = place.root
            && let (Some(from), Some(to)) = (
                cloud::place_of(root, "/", webp),
                cloud::place_of(root, "/", path),
            )
        {
            for one in queue::list(conn, place.profile_id)? {
                if one.direction == queue::Direction::Replace
                    && cloud::key_of(&one.written) == from.key
                {
                    queue::drop(conn, place.profile_id, &one.id)?;
                }
            }
            queue::repoint(conn, place.profile_id, &from.written, &to.written)?;
        }
        Ok(())
    });
    if let Err(cause) = undone {
        crate::log::error(
            "pictures",
            &format!("could not take back {}: {cause}", path.display()),
        );
    }
}

/// A few of the pictures, spread over their sizes, to read what writing
/// all of them would free: at most `most`, the largest and the smallest
/// among them.
pub fn sample(ready: &[Candidate], most: usize) -> Vec<&Candidate> {
    let mut sorted: Vec<&Candidate> = ready.iter().collect();
    sorted.sort_by_key(|one| one.stand.size);
    if sorted.len() <= most {
        return sorted;
    }
    if most < 2 {
        return sorted.into_iter().rev().take(most).collect();
    }
    let last = sorted.len() - 1;
    (0..most).map(|at| sorted[at * last / (most - 1)]).collect()
}

/// What writing the pictures would free, read from a sample: each kind of
/// picture by what its sampled ones came to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct PictureEstimate {
    /// The pictures that would be written now.
    pub ready: Tally,
    /// Those of works not out long enough yet.
    pub waiting: Tally,
    /// What the disk would get back, about, once the originals are let go.
    #[ts(type = "number")]
    pub freed: u64,
    /// How many were read to say so.
    pub sampled: usize,
}

/// The group a picture is judged with: a photograph and a PNG come to very
/// different shares.
pub fn group_of(path: &Path) -> &'static str {
    match path
        .extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("png") => "png",
        Some("bmp") => "bmp",
        _ => "jpeg",
    }
}

/// What the pictures `ready` would free, from what their sample came to:
/// for each group, its sampled pictures' share written, applied to all of
/// it - a group nobody sampled frees nothing in the estimate.
pub fn estimate(
    ready: &[Candidate],
    waiting: &[Candidate],
    sampled: &[(&Candidate, Option<u64>)],
) -> PictureEstimate {
    let mut groups: HashMap<&str, (u64, u64)> = HashMap::new();
    for (candidate, written) in sampled {
        let entry = groups.entry(group_of(&candidate.path)).or_default();
        entry.0 += candidate.stand.size;
        // Kept as it is, a picture frees nothing.
        entry.1 += written.unwrap_or(candidate.stand.size);
    }
    let mut freed: u128 = 0;
    for candidate in ready {
        if let Some(&(before, after)) = groups.get(group_of(&candidate.path))
            && before > after
        {
            // The share saved, in whole numbers: no rounding of a float to
            // say a size.
            freed +=
                u128::from(candidate.stand.size) * u128::from(before - after) / u128::from(before);
        }
    }
    PictureEstimate {
        ready: Tally::of(ready),
        waiting: Tally::of(waiting),
        freed: u64::try_from(freed).unwrap_or(u64::MAX),
        sampled: sampled.len(),
    }
}

#[cfg(test)]
mod tests;
