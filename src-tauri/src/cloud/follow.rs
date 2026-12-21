//! A file the cloud holds, moved on the disk (v0.257, ADR 0152, wish
//! 10111).
//!
//! The record follows at once, in the gesture that moves the file: what the
//! cloud holds of it is known by its new steps, so the file stands as up
//! where it is now, and as nothing where it was. The copy in the cloud is
//! still where it went up, and the record says so, until a move waiting in
//! the queue brings it to the new steps through a plugin that offers
//! `move` - the bytes never come down. Transfers asked of the file go with
//! it.
//!
//! Called off, a move puts the record back where the copy is: the file is
//! then as it was before v0.257 - its copy only there at the old steps, and
//! the file never sent at the new.

use std::path::Path;

use rusqlite::Connection;

use super::{Placed, key_of, place_of, queue, record};
use crate::error::Result;

/// The file `from` moved to `to` on the disk, both under the media folder
/// `root`: what the cloud holds of it follows. Whether the cloud held it.
///
/// A file outside the media folder has no place in the cloud. One whose new
/// steps the cloud knows as another file's is not followed: the two would
/// be one record, and the caller refuses such a move before it is made.
pub fn moved(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
    from: &Path,
    to: &Path,
    at: &str,
) -> Result<bool> {
    let (Some(from), Some(to)) = (place_of(root, "/", from), place_of(root, "/", to)) else {
        return Ok(false);
    };
    follow(conn, profile_id, &from, &to, at)
}

/// Every file the cloud holds under the folder `from`, under the media
/// folder `from_root`, follows the folder to `to` under `to_root`: a work's
/// folder renamed with its work, or carried with the media folder to
/// another layout. A file shifted alone - one of a shared folder named
/// after its work - follows as itself. Answers with how many follow.
pub fn shifted(
    conn: &Connection,
    profile_id: &str,
    roots: (&Path, &Path),
    from: &Path,
    to: &Path,
    at: &str,
) -> Result<usize> {
    let (from_root, to_root) = roots;
    let (Some(from), Some(to)) = (place_of(from_root, "/", from), place_of(to_root, "/", to))
    else {
        return Ok(0);
    };
    if record::get(conn, profile_id, &from.key)?.is_some() {
        return Ok(usize::from(follow(conn, profile_id, &from, &to, at)?));
    }
    let mut followed = 0;
    for known in record::under(conn, profile_id, &from.key)? {
        let Some(rest) = below(&known.written, &from.written) else {
            continue;
        };
        let written = format!("{}/{rest}", to.written);
        let to = Placed {
            key: key_of(&written),
            remote: String::new(),
            written,
        };
        let from = Placed {
            key: known.key.clone(),
            written: known.written.clone(),
            remote: known.remote.clone(),
        };
        if follow(conn, profile_id, &from, &to, at)? {
            followed += 1;
        }
    }
    Ok(followed)
}

/// The steps of `written` below the folder `folder`, matched as the disk
/// matches names.
fn below<'a>(written: &'a str, folder: &str) -> Option<&'a str> {
    let depth = folder.split('/').filter(|step| !step.is_empty()).count();
    let steps: Vec<&str> = written.split('/').collect();
    if steps.len() <= depth || key_of(&steps[..depth].join("/")) != key_of(folder) {
        return None;
    }
    let skipped: usize = steps[..depth].iter().map(|step| step.len() + 1).sum();
    written.get(skipped..)
}

fn follow(
    conn: &Connection,
    profile_id: &str,
    from: &Placed,
    to: &Placed,
    at: &str,
) -> Result<bool> {
    if from.written == to.written {
        return Ok(false);
    }
    queue::repoint(conn, profile_id, &from.written, &to.written)?;
    let Some(known) = record::get(conn, profile_id, &from.key)? else {
        return Ok(false);
    };
    if from.key != to.key && record::get(conn, profile_id, &to.key)?.is_some() {
        return Ok(false);
    }
    record::rekey(conn, profile_id, &from.key, to)?;
    queue::ask_move(
        conn,
        profile_id,
        &from.written,
        &to.written,
        known.size,
        None,
        at,
    )?;
    Ok(true)
}

/// What a file moved on the disk to `to` meets in the cloud, before it
/// moves: a transfer of it under way - it stays until that is done - or
/// another file the cloud holds at its new steps. The refusal to make, or
/// none.
pub fn hindrance(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
    from: &Path,
    to: &Path,
) -> Result<Option<crate::error::Error>> {
    let (Some(from), Some(to)) = (place_of(root, "/", from), place_of(root, "/", to)) else {
        return Ok(None);
    };
    let name = |place: &str| place.rsplit('/').next().unwrap_or_default().to_owned();
    // The file on its way is named as it is now, not as it was to be.
    if queue::under_way(conn, profile_id, &from.written)? {
        return Ok(Some(
            crate::error::Error::refused("cloud.underWay").param("name", name(&from.written)),
        ));
    }
    if from.key != to.key && record::get(conn, profile_id, &to.key)?.is_some() {
        return Ok(Some(
            crate::error::Error::refused("cloud.nameTaken").param("name", name(&to.written)),
        ));
    }
    Ok(None)
}

/// A move asked for no longer (v0.257): the record goes back to the steps
/// the copy is at, and the file at the new steps is one the cloud does not
/// hold. Nothing, when the record no longer follows the move.
pub fn called_off(
    conn: &Connection,
    profile_id: &str,
    moved_from: &str,
    written: &str,
) -> Result<()> {
    let Some(known) = record::get(conn, profile_id, &key_of(written))? else {
        return Ok(());
    };
    let back = Placed {
        key: key_of(moved_from),
        written: moved_from.to_owned(),
        remote: known.remote.clone(),
    };
    if back.key != known.key && record::get(conn, profile_id, &back.key)?.is_some() {
        record::forget(conn, profile_id, &known.key)?;
        return Ok(());
    }
    record::rekey(conn, profile_id, &known.key, &back)?;
    record::away(conn, profile_id, &back.key)?;
    Ok(())
}
