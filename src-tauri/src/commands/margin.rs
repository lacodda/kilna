//! The notes in the margin of a version (v1.38, ADR 0195).

use tauri::State;

use crate::actions;
use crate::error::{Error, Result};
use crate::margin::{self, MarginNote, MarginNotePatch, NewMarginNote, PlacedNote};
use crate::state::AppState;

/// The notes a version shows, each at its lines in it.
#[tauri::command(async)]
pub fn list_margin_notes(
    state: State<'_, AppState>,
    version_id: String,
) -> Result<Vec<PlacedNote>> {
    let conn = state.conn();
    let version = crate::work::version::get(&conn, &version_id)?
        .ok_or_else(|| Error::not_found("version", &version_id))?;
    margin::for_version(&conn, &version)
}

#[tauri::command]
pub fn create_margin_note(state: State<'_, AppState>, note: NewMarginNote) -> Result<MarginNote> {
    actions::margin::create(&state.conn(), note)
}

#[tauri::command]
pub fn update_margin_note(
    state: State<'_, AppState>,
    id: String,
    patch: MarginNotePatch,
) -> Result<MarginNote> {
    actions::margin::update(&state.conn(), &id, patch)
}

#[tauri::command]
pub fn delete_margin_note(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::margin::delete(&state.conn(), &id)
}
