//! The player's mixtapes: queues kept under a name.

use tauri::State;

use super::active;
use crate::actions;
use crate::error::Result;
use crate::mixtape::{self, Mixtape, MixtapePatch, NewMixtape};
use crate::state::AppState;

/// Every mixtape of the active profile, by name.
#[tauri::command]
pub fn list_mixtapes(state: State<'_, AppState>) -> Result<Vec<Mixtape>> {
    let conn = state.conn();
    mixtape::list(&conn, &active(&conn)?)
}

#[tauri::command]
pub fn create_mixtape(state: State<'_, AppState>, mixtape: NewMixtape) -> Result<Mixtape> {
    actions::mixtape::create(&state.conn(), mixtape)
}

#[tauri::command]
pub fn update_mixtape(
    state: State<'_, AppState>,
    id: String,
    patch: MixtapePatch,
) -> Result<Mixtape> {
    actions::mixtape::update(&state.conn(), &id, patch)
}

#[tauri::command]
pub fn delete_mixtape(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::mixtape::delete(&state.conn(), &id)
}
