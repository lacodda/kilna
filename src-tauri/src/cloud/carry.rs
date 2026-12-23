//! One transfer, carried (v0.193, ADR 0113).
//!
//! Read in three steps so that the space is held only for the reading and
//! the writing, never while bytes go up or down: [`job`] reads what the
//! transfer needs, [`carry`] moves the file through the cloud, and
//! [`finish`] writes down what was done - and only then, for a file whose
//! place is to be freed, takes it off the disk.
//!
//! A move (v0.257, ADR 0152) carries no bytes: the copy the cloud holds at
//! the steps a file had goes to the steps it has now.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use rusqlite::Connection;

use super::queue::{Direction, Transfer};
use super::record::{self, CloudFile};
use super::{Cloud, Placed, key_of, local_of};
use crate::error::{Error, Result};
use crate::file_index::{Stand, stand_of};
use crate::plugin::storage::{allowance, asking, remote_path};
use crate::plugin::{Progress, Run};
use crate::profile::config::Freed;

/// What a transfer needs to be carried.
#[derive(Debug, Clone)]
pub struct Job {
    pub transfer: Transfer,
    pub placed: Placed,
    /// The file on the disk it goes from or comes to.
    pub local: PathBuf,
    /// What the cloud is known to hold of it.
    pub record: Option<CloudFile>,
    /// A move: where in the cloud its copy is.
    pub from: Option<String>,
    /// The space's folder in the cloud.
    pub folder: String,
    /// Its place in the cloud holds the copy of another file still, one
    /// moved on the disk whose copy waits to follow (v0.257): nothing goes
    /// up over it.
    pub held: bool,
}

/// What a transfer needs, read from the space: the file's place on the disk
/// under `root` and in the cloud under `folder`.
pub fn job(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
    folder: &str,
    transfer: Transfer,
) -> Result<Job> {
    let key = key_of(&transfer.written);
    let placed = Placed {
        remote: remote_path(&format!("{folder}/{}", transfer.written)),
        written: transfer.written.clone(),
        key: key.clone(),
    };
    let from = transfer
        .moved_from
        .as_deref()
        .map(|from| remote_path(&format!("{folder}/{from}")));
    let held = matches!(transfer.direction, Direction::Up | Direction::Replace)
        && record::holding(conn, profile_id, &placed.remote, &key)?.is_some();
    Ok(Job {
        local: local_of(root, &transfer.written),
        record: record::get(conn, profile_id, &key)?,
        placed,
        from,
        folder: remote_path(folder),
        held,
        transfer,
    })
}

/// What carrying a transfer did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    /// The file is in the cloud as it stands here; `sent` when its bytes
    /// went up now, not found there already.
    Up { stand: Stand, sent: bool },
    /// The file is back on the disk.
    Down { stand: Stand },
    /// Nothing to send: the disk no longer has the file, and the cloud is
    /// known to.
    Gone,
    /// The copy in the cloud is at the file's steps now (v0.257): moved
    /// from `from`, or found there already.
    Moved { found: Found },
}

/// Where a move found the copy it was to bring (v0.257).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// Where it went up: moved from there now.
    Moved,
    /// At the new steps already - a move whose answer was lost.
    There,
    /// At both: the one at the old steps, of the same size, let go.
    Twice,
}

/// The way a transfer is followed while it runs: stopped when `cancel` is
/// raised, its progress told as it comes.
pub struct Following<'a> {
    pub cancel: &'a AtomicBool,
    pub on_progress: &'a mut dyn FnMut(Progress),
}

impl Following<'_> {
    /// One call to the cloud, followed this way, within `limit`.
    pub fn run(&mut self, limit: std::time::Duration) -> Run<'_> {
        Run {
            limit,
            cancel: self.cancel,
            on_progress: &mut *self.on_progress,
        }
    }
}

/// Move the file through the cloud.
///
/// Up, the cloud is asked first what it holds at the place: a file of the
/// same size is taken as this one - sent before a quit, or found there -
/// and not sent again; one of another size is replaced. What was sent is
/// read back with a reading of its own. The file must still stand as it
/// stood when it was read: one written while it went up is not the one
/// sent.
///
/// Down, it comes to a `.part` beside its place and takes the place only
/// once all of it is here; a file already in the place is kept. It comes
/// from where the cloud is known to keep it: the copy of a file moved on
/// the disk may wait at the steps it went up at.
///
/// A move asks the cloud about both places first: a copy at the new one
/// already, of the size known, is this file's - a move done whose answer
/// was lost - and the one left at the old place, of the same size, goes
/// into the service's bin; a file of another size at the new place is
/// another file, and the move is refused rather than made over it.
pub fn carry(cloud: &dyn Cloud, job: &Job, following: &mut Following<'_>) -> Result<Carried> {
    let remote = &job.placed.remote;
    match job.transfer.direction {
        Direction::Move => {
            let from = job
                .from
                .as_deref()
                .ok_or_else(|| Error::refused("cloud.notKnown").param("path", remote.clone()))?;
            let size = job
                .record
                .as_ref()
                .map_or(job.transfer.size, |known| known.size);
            let old = cloud.stat(from, following.run(asking()))?;
            let new = cloud.stat(remote, following.run(asking()))?;
            let found = match (old, new) {
                (Some(_), None) => {
                    cloud.move_file(from, remote, size, following.run(asking()))?;
                    Found::Moved
                }
                (None, Some(there)) if there.size == Some(size) => Found::There,
                (Some(old), Some(there)) if there.size == Some(size) && old.size == there.size => {
                    cloud.remove(from, following.run(asking()))?;
                    Found::Twice
                }
                (_, Some(_)) => {
                    return Err(Error::refused("cloud.moveTaken").param("path", remote.clone()));
                }
                (None, None) => {
                    return Err(Error::refused("cloud.copyGone").param("path", from.to_owned()));
                }
            };
            Ok(Carried::Moved { found })
        }
        Direction::Up => send(cloud, job, following),
        // Up first, then the copy it replaces: never a moment with neither
        // in the cloud (v0.260).
        Direction::Replace => {
            let Carried::Up { stand, sent } = send(cloud, job, following)? else {
                return Err(Error::refused("cloud.fileMissing")
                    .param("path", job.local.to_string_lossy().into_owned()));
            };
            if let Some(from) = job.from.as_deref()
                && from != remote
                && cloud.stat(from, following.run(asking()))?.is_some()
            {
                cloud.remove(from, following.run(asking()))?;
            }
            Ok(Carried::Up { stand, sent })
        }
        Direction::Down => {
            let Some(known) = job.record.as_ref() else {
                return Err(Error::refused("cloud.notKnown").param("path", remote.clone()));
            };
            if let Some(stand) = stand_of(&job.local) {
                if stand.size == known.size {
                    return Ok(Carried::Down { stand });
                }
                return Err(Error::refused("cloud.localDiffers")
                    .param("path", job.local.to_string_lossy().into_owned()));
            }
            if let Some(parent) = job.local.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let part = part_of(&job.local);
            let _ = std::fs::remove_file(&part);
            if let Err(error) = cloud.get(
                &known.remote,
                &part,
                known.size,
                following.run(allowance(known.size)),
            ) {
                let _ = std::fs::remove_file(&part);
                return Err(error);
            }
            std::fs::rename(&part, &job.local).inspect_err(|_| {
                let _ = std::fs::remove_file(&part);
            })?;
            let stand = stand_of(&job.local).ok_or_else(|| {
                Error::refused("cloud.notHere")
                    .param("path", job.local.to_string_lossy().into_owned())
            })?;
            Ok(Carried::Down { stand })
        }
    }
}

/// Where a file comes down to before it takes its place: beside it, under a
/// name no list shows.
pub fn part_of(local: &Path) -> PathBuf {
    let mut name = local.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    local.with_file_name(name)
}

/// Send the file up to its place, as an upload and a replacement do: the
/// cloud asked first what it holds there, what was sent read back, and the
/// file still standing as it was read.
fn send(cloud: &dyn Cloud, job: &Job, following: &mut Following<'_>) -> Result<Carried> {
    let remote = &job.placed.remote;
    if job.held {
        return Err(Error::refused("cloud.placeHeld").param("path", remote.clone()));
    }
    let Some(stand) = stand_of(&job.local) else {
        if job.record.is_some() {
            return Ok(Carried::Gone);
        }
        return Err(Error::refused("cloud.fileMissing")
            .param("path", job.local.to_string_lossy().into_owned()));
    };
    let there = cloud.stat(remote, following.run(asking()))?;
    let sent = match there {
        Some(entry) if entry.size == Some(stand.size) => false,
        Some(_) => {
            cloud.remove(remote, following.run(asking()))?;
            cloud.put(
                &job.local,
                remote,
                stand.size,
                following.run(allowance(stand.size)),
            )?;
            true
        }
        None => {
            cloud.put(
                &job.local,
                remote,
                stand.size,
                following.run(allowance(stand.size)),
            )?;
            true
        }
    };
    // Read back, apart from what sending said: a client that answers
    // for an upload it never checked is caught by a second reading
    // before anything is written down, let alone taken off the disk.
    if sent {
        let there = cloud.stat(remote, following.run(asking()))?;
        if there.as_ref().and_then(|entry| entry.size) != Some(stand.size) {
            return Err(Error::refused("cloud.notThere").param("path", remote.clone()));
        }
    }
    if stand_of(&job.local) != Some(stand) {
        return Err(Error::refused("cloud.changedWhileSending")
            .param("path", job.local.to_string_lossy().into_owned()));
    }
    Ok(Carried::Up { stand, sent })
}

/// What finishing did with the file on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finished {
    Up,
    Freed,
    Down,
    Moved,
}

/// Write down what carrying did, and free the file's place when the
/// transfer asked for it: into the recycle bin through `bin`, or deleted,
/// as the space says - and only while the file still stands as it went up.
/// `preview` is the picture kept of it, when one was made.
#[allow(clippy::too_many_arguments)]
pub fn finish(
    conn: &Connection,
    profile_id: &str,
    job: &Job,
    carried: Carried,
    freed: Freed,
    bin: &dyn Fn(&Path) -> std::result::Result<(), String>,
    preview: Option<&str>,
    at: &str,
) -> Result<Finished> {
    match carried {
        Carried::Down { stand } => {
            record::back(conn, profile_id, &job.placed.key, stand)?;
            Ok(Finished::Down)
        }
        Carried::Moved { .. } => {
            if let Some(from) = job.from.as_deref() {
                record::moved(conn, profile_id, from, &job.placed.remote)?;
            }
            Ok(Finished::Moved)
        }
        Carried::Gone => {
            if job.transfer.free {
                record::freed(conn, profile_id, &job.placed.key, preview)?;
                return Ok(Finished::Freed);
            }
            Ok(Finished::Up)
        }
        Carried::Up { stand, .. } => {
            record::up(conn, profile_id, &job.placed, stand, at)?;
            // A replacement: the copy it took away is known no longer.
            if job.transfer.direction == Direction::Replace
                && let Some(replaced) = job.transfer.moved_from.as_deref()
                && replaced != job.transfer.written
            {
                record::forget(conn, profile_id, &key_of(replaced))?;
            }
            if !job.transfer.free {
                return Ok(Finished::Up);
            }
            if stand_of(&job.local) != Some(stand) {
                return Err(Error::refused("cloud.changedWhileSending")
                    .param("path", job.local.to_string_lossy().into_owned()));
            }
            let path = job.local.to_string_lossy().into_owned();
            match freed {
                Freed::RecycleBin => bin(&job.local).map_err(|cause| {
                    Error::refused("cloud.notFreed")
                        .param("path", path.clone())
                        .param("cause", cause)
                })?,
                Freed::Delete => std::fs::remove_file(&job.local).map_err(|cause| {
                    Error::refused("cloud.notFreed")
                        .param("path", path.clone())
                        .param("cause", cause.to_string())
                })?,
            }
            record::freed(conn, profile_id, &job.placed.key, preview)?;
            Ok(Finished::Freed)
        }
    }
}
