//! Whether an old mark still means what a new one does (ADR 0206).

use tauri::State;

use super::active;
use crate::calibration::{self, Calibration};
use crate::error::Result;
use crate::state::AppState;

/// The old works this month asks to be scored again, and how far the marks
/// have moved. `today` is the person's day, which only the window knows.
#[tauri::command]
pub fn score_calibration(
    state: State<'_, AppState>,
    kind: String,
    today: String,
) -> Result<Calibration> {
    let conn = state.conn();
    calibration::read(&conn, &active(&conn)?, &kind, &today)
}
