//! Moving a space's media folder (v0.192): the gesture around
//! [`crate::folder::relocate`], which plans the move and carries it out.

use std::path::PathBuf;

use rusqlite::Connection;

use super::gesture_in;
use crate::error::{Error, Result};
use crate::folder::relocate::{self, MediaMoveRequest, MediaMoved, MediaShift};

/// Move the media folder as the person saw it planned - `seen` is the
/// moves the plan showed - in one gesture with one undo. The new place is
/// made when it is not there, and taken away again when the move is
/// refused.
pub fn move_media_folder(
    conn: &Connection,
    profile_id: &str,
    request: &MediaMoveRequest,
    seen: &[MediaShift],
) -> Result<MediaMoved> {
    let ready = relocate::ready(conn, profile_id, request, seen)?;
    let to_root = PathBuf::from(&ready.plan.to_root);
    let made_root = !to_root.exists();
    if made_root {
        std::fs::create_dir_all(&to_root).map_err(|cause| {
            Error::refused("folder.createFailed")
                .param("path", ready.plan.to_root.clone())
                .param("cause", cause.to_string())
        })?;
    }
    let moved = gesture_in(conn, profile_id, "media.move", |act| {
        act.param("id", profile_id);
        act.param("rootBefore", ready.plan.from_root.clone());
        act.param("rootAfter", ready.plan.to_root.clone());
        act.param("count", ready.shifts.len());
        act.json("shifts", &relocate::paths(&ready.shifts))?;
        // The templates are the one part a replay rebuilds: the root and
        // the rows are this machine's (see `replay.rs`).
        if !ready.plan.templates.is_empty() {
            act.json("config", &ready.after)?;
            act.json("before", &ready.before)?;
        }
        act.stamped();
        relocate::carry_out(act, profile_id, &ready, act.at())
    });
    match moved {
        Ok(moved) => {
            relocate::tidy(&ready);
            Ok(moved)
        }
        Err(refused) => {
            if made_root {
                let _ = std::fs::remove_dir(&to_root);
            }
            Err(refused)
        }
    }
}
