//! The stretches a short is cut from.

use tauri::State;

use crate::actions;
use crate::cut::{self, Cut, CutPatch, NewCut, Shot};
use crate::error::Result;
use crate::parts::DonorParts;
use crate::state::AppState;
use crate::trash::Entity;

/// The stretches a short is spliced from, in order.
#[tauri::command]
pub fn list_cuts(state: State<'_, AppState>, work_id: String) -> Result<Vec<Cut>> {
    cut::for_work(&state.conn(), &work_id)
}

/// What has been cut out of this work — the question a donor's card asks.
#[tauri::command]
pub fn list_cuts_from(state: State<'_, AppState>, source_id: String) -> Result<Vec<Cut>> {
    cut::from_source(&state.conn(), &source_id)
}

#[tauri::command]
pub fn create_cut(state: State<'_, AppState>, cut: NewCut) -> Result<Cut> {
    actions::cut::create(&state.conn(), cut)
}

#[tauri::command]
pub fn update_cut(state: State<'_, AppState>, id: String, patch: CutPatch) -> Result<Cut> {
    actions::cut::update(&state.conn(), &id, patch)
}

#[tauri::command]
pub fn reorder_cuts(
    state: State<'_, AppState>,
    work_id: String,
    ids: Vec<String>,
) -> Result<Vec<Cut>> {
    actions::cut::reorder(&state.conn(), &work_id, &ids)
}

#[tauri::command]
pub fn delete_cut(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Cut, &id)
}

/// What a short is, told to something that can cut video: the stretches in
/// order, each beside the donor's finished file on disk (ADR 0070). The core
/// does not run ffmpeg (decision of 2026-09-11).
#[tauri::command]
pub fn cut_shot_list(state: State<'_, AppState>, work_id: String) -> Result<Vec<Shot>> {
    let conn = state.conn();
    let work = crate::work::get(&conn, &work_id)?
        .ok_or_else(|| crate::error::Error::not_found("work", work_id.clone()))?;
    let config = crate::profile::config_for(&conn, &work.profile_id)?;
    cut::shot_list(&conn, &config, &work_id)
}

/// Where a short could be cut from, video by video: where each video's parts
/// begin and the parts worth a short, as a plugin heard them and as the words
/// and the scenes place them, and what the short's siblings already took out
/// of it (ADR 0071). Nothing here is a stretch until it is taken.
#[tauri::command(async)]
pub fn cut_parts(state: State<'_, AppState>, work_id: String) -> Result<Vec<DonorParts>> {
    let conn = state.conn();
    let work = crate::work::get(&conn, &work_id)?
        .ok_or_else(|| crate::error::Error::not_found("work", work_id.clone()))?;
    let config = crate::profile::config_for(&conn, &work.profile_id)?;
    crate::parts::for_short(&conn, &config, &work_id)
}

/// A short on its Build tab (v0.168): the look it wears, what it lacks, its
/// words and its newest build.
#[tauri::command]
pub fn short_view(state: State<'_, AppState>, work_id: String) -> Result<crate::short::ShortView> {
    crate::short::view(&state.conn(), &work_id)
}

/// Lay the layers the window drew for a short where its builder is handed
/// them (v0.168): files of the system's temporary folder, nothing of the
/// workspace.
#[tauri::command]
pub fn stage_short_layers(
    work_id: String,
    placed: serde_json::Value,
    layers: Vec<crate::short::Layer>,
) -> Result<()> {
    crate::short::stage(&crate::short::layers_dir(&work_id), &placed, &layers)
}

/// The style a space's shorts are built in while it has set none (v0.168):
/// what the constructor opens on.
#[tauri::command]
pub fn short_style_default() -> crate::profile::config::ShortStyle {
    crate::profile::config::ShortStyle::default()
}

/// How a short's stretches stood before each of their last changes (v1.9.3).
#[tauri::command(async)]
pub fn cuts_before(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<Vec<crate::cut_history::CutsBefore>> {
    crate::cut_history::of_work(&state.conn(), &work_id)
}

/// Bring them back to how they stood before the change `operation` names.
#[tauri::command]
pub fn bring_cuts_back(
    state: State<'_, AppState>,
    work_id: String,
    operation: String,
) -> Result<Vec<crate::cut::Cut>> {
    actions::cut::bring_back(&state.conn(), &work_id, &operation)
}
