//! The trash, and undo: taking back what was deleted, and what was done last.

use tauri::State;

use super::active;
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

#[tauri::command]
pub fn restore_deletion(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::trash::restore(&state.conn(), &id)
}

#[tauri::command]
pub fn purge_deletion(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::trash::purge(&state.conn(), &id)
}

/// Put several entries back at once: how many came, and why the rest did not.
#[tauri::command]
pub fn restore_deletions(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<actions::BulkOutcome> {
    actions::trash::restore_many(&state.conn(), &ids)
}

#[tauri::command]
pub fn purge_deletions(state: State<'_, AppState>, ids: Vec<String>) -> Result<usize> {
    actions::trash::purge_many(&state.conn(), &ids)
}

#[tauri::command]
pub fn empty_trash(state: State<'_, AppState>) -> Result<usize> {
    actions::trash::empty(&state.conn())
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
    let undone = {
        let conn = state.conn();
        let undone = actions::trash::undo(&conn, &operation);
        if undone.is_ok() {
            // A rename taken back takes its folder's name back (v0.258,
            // ADR 0153).
            super::assets::tell_if_moved(&app, crate::asset::home::follow_all_quietly(&conn));
        }
        undone
    };
    // A profile back on the base it stood on: the space is of that kind
    // again (v1.40).
    if undone
        .as_ref()
        .is_ok_and(|back| back.action.ends_with("profile.rebase"))
    {
        let active = crate::profile::active(&state.conn())?;
        if let Some(active) = active {
            state.name_kind(&active.key)?;
        }
    }
    // A move taken back that a held folder refused: what holds it is
    // asked with the space let go (v0.264).
    undone.map_err(crate::holders::named)
}

/// What the last undo took back, while nothing has been done since (v1.9.3).
#[tauri::command]
pub fn last_undone(state: State<'_, AppState>) -> Result<Option<undo::Undoable>> {
    undo::again::offer(&state.conn())
}

/// Do it again.
#[tauri::command]
pub fn redo_last(state: State<'_, AppState>, operation: String) -> Result<undo::Undoable> {
    actions::trash::redo(&state.conn(), &operation)
}

/// The changes of a work that still stand, each with what stands on it
/// (v1.9.3).
#[tauri::command(async)]
pub fn work_changes(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<Vec<undo::aside::WorkChange>> {
    undo::aside::of_work(&state.conn(), &work_id)
}

/// Take back one change from the middle, and leave what came after it.
#[tauri::command]
pub fn undo_change(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    operation: String,
) -> Result<undo::Undoable> {
    let undone = {
        let conn = state.conn();
        let undone = actions::trash::undo_change(&conn, &operation);
        if undone.is_ok() {
            super::assets::tell_if_moved(&app, crate::asset::home::follow_all_quietly(&conn));
        }
        undone
    };
    undone.map_err(crate::holders::named)
}
