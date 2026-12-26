//! Which of two works is stronger, and the order it puts them in (ADR 0204).

use tauri::State;

use super::active;
use crate::actions;
use crate::error::Result;
use crate::pairing::{self, NewPairing, Pair, Places};
use crate::state::AppState;

/// The next two works of a kind to be told apart, by their texts.
#[tauri::command]
pub fn next_pair(state: State<'_, AppState>, kind: String) -> Result<Option<Pair>> {
    let conn = state.conn();
    pairing::next(&conn, &active(&conn)?, &kind)
}

/// Say which of the two is stronger.
#[tauri::command]
pub fn answer_pair(state: State<'_, AppState>, pairing: NewPairing) -> Result<()> {
    actions::pairing::answer(&state.conn(), &pairing)
}

/// Where the works of a kind stand by the answers, beside where their scores
/// would put them.
#[tauri::command]
pub fn work_places(state: State<'_, AppState>, kind: String) -> Result<Places> {
    let conn = state.conn();
    pairing::places(&conn, &active(&conn)?, &kind, &crate::time::now())
}
