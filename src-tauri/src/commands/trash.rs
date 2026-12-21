//! The trash, and undo: taking back what was deleted, and what was done last.

use tauri::{AppHandle, State};

use super::{active, pictures};
use crate::actions;
use crate::error::Result;
use crate::state::AppState;
use crate::trash::{self, Deletion};
use crate::undo;

/// Everything in the active profile's trash, newest first.
#[tauri::command]
pub fn list_deletions(state: State<'_, AppState>) -> Result<Vec<Deletion>> {
    let conn = state.conn();
    trash::list(&conn, &active(&conn)?)
}

/// Put an entry back: a thing deleted, or the original of a picture
/// written as WebP (v0.260) - the one a gesture of the space, the other a
/// file of this machine.
#[tauri::command]
pub fn restore_deletion(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let conn = state.conn();
    if pictures::is_held(&conn, &id)? {
        return pictures::restore(&app, &conn, &id);
    }
    actions::trash::restore(&conn, &id)
}

#[tauri::command]
pub fn purge_deletion(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let conn = state.conn();
    if pictures::is_held(&conn, &id)? {
        return pictures::purge(&app, &conn, &id);
    }
    actions::trash::purge(&conn, &id)
}

/// The ticked entries split by kind: the originals held, and the rest.
fn split(conn: &rusqlite::Connection, ids: Vec<String>) -> Result<(Vec<String>, Vec<String>)> {
    let mut held = Vec::new();
    let mut deleted = Vec::new();
    for id in ids {
        if pictures::is_held(conn, &id)? {
            held.push(id);
        } else {
            deleted.push(id);
        }
    }
    Ok((held, deleted))
}

/// Put several entries back at once: how many came, and why the rest did not.
#[tauri::command]
pub fn restore_deletions(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<actions::BulkOutcome> {
    let conn = state.conn();
    let (held, deleted) = split(&conn, ids)?;
    let mut outcome = if deleted.is_empty() {
        actions::BulkOutcome {
            changed: 0,
            skipped: Vec::new(),
        }
    } else {
        actions::trash::restore_many(&conn, &deleted)?
    };
    for id in held {
        match pictures::restore(&app, &conn, &id) {
            Ok(()) => outcome.changed += 1,
            Err(cause) => outcome.skipped.push(actions::Skipped {
                id,
                title: None,
                reason: cause.reason(),
            }),
        }
    }
    Ok(outcome)
}

#[tauri::command]
pub fn purge_deletions(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<usize> {
    let conn = state.conn();
    let (held, deleted) = split(&conn, ids)?;
    let mut gone = if deleted.is_empty() {
        0
    } else {
        actions::trash::purge_many(&conn, &deleted)?
    };
    for id in held {
        pictures::purge(&app, &conn, &id)?;
        gone += 1;
    }
    Ok(gone)
}

/// Empty the trash: what was deleted, and the originals held.
#[tauri::command]
pub fn empty_trash(app: AppHandle, state: State<'_, AppState>) -> Result<usize> {
    let conn = state.conn();
    let deleted = actions::trash::empty(&conn)?;
    Ok(deleted + pictures::empty(&app, &conn)?)
}

/// What pressing undo would take back, or what stops it.
///
/// Read fresh rather than remembered by the window: between the last action
/// and the keystroke, a sweep or a second window may have written, and an
/// offer built from a stale memory would name the wrong thing.
#[tauri::command]
pub fn last_undoable(state: State<'_, AppState>) -> Result<undo::UndoOffer> {
    undo::offer(&state.conn())
}

#[tauri::command]
pub fn undo_last(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    operation: String,
) -> Result<undo::Undoable> {
    let conn = state.conn();
    let undone = actions::trash::undo(&conn, &operation)?;
    // A rename taken back takes its folder's name back (v0.258, ADR 0153).
    super::assets::tell_if_moved(&app, crate::asset::home::follow_all_quietly(&conn));
    Ok(undone)
}
