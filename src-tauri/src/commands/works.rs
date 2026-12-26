//! Works: made, read, changed, cloned, and the catalogue that lists them.

use tauri::State;

use super::active;
use crate::actions::{self, BulkOutcome};
use crate::card;
use crate::error::Result;
use crate::profile;
use crate::score::{self, ScoredWork};
use crate::state::AppState;
use crate::trash::Entity;
use crate::work::{self, NewWork, Work, WorkFilter, WorkPatch};

#[tauri::command]
pub fn list_works(state: State<'_, AppState>, filter: Option<WorkFilter>) -> Result<Vec<Work>> {
    let conn = state.conn();
    work::list(&conn, &active(&conn)?, &filter.unwrap_or_default())
}

#[tauri::command]
pub fn get_work(state: State<'_, AppState>, id: String) -> Result<Option<Work>> {
    work::get(&state.conn(), &id)
}

#[tauri::command]
pub fn create_work(state: State<'_, AppState>, work: NewWork) -> Result<Work> {
    actions::work::create(&state.conn(), work)
}

#[tauri::command]
pub fn update_work(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    patch: WorkPatch,
) -> Result<Work> {
    let staged = patch.stage.is_some();
    let renamed = patch.title.is_some() || patch.kind.is_some();
    let conn = state.conn();
    let work = actions::work::update(&conn, &id, patch)?;
    // A stage raised to where texts are scored from is a reason to score
    // this one; lowered, it is not one to score, and the check says so.
    if staged {
        super::assistant::text_touched(&app, &id, super::assistant::Asked::Now);
    }
    // Called something else, or of another kind, the folder of the files
    // kilna keeps for it is too (v0.258, ADR 0153).
    if renamed {
        let moved =
            crate::asset::home::follow_quietly(&conn, crate::asset::home::work_owner(&conn, &id));
        super::assets::tell_if_moved(&app, moved);
    }
    Ok(work)
}

/// The Cover tab of a work (v0.88): the prompt written from its cover for
/// one of its doors' shapes, the scheme drawn from the same settings, and
/// what the channel's card offers the constructor. Written here, once, so
/// the tab and an agent read the same words.
#[tauri::command]
pub fn cover_view(
    state: State<'_, AppState>,
    id: String,
    format: Option<String>,
) -> Result<crate::cover::read::CoverView> {
    crate::cover::read::view(&state.conn(), &id, format.as_deref())
}

/// The frame of a work as it is copied into a generator: the still - built
/// from the cover without its words, or written whole - the loop written
/// from its settings, the negative (v0.86, v0.88).
#[tauri::command]
pub fn frame_view(state: State<'_, AppState>, id: String) -> Result<crate::cover::read::FrameView> {
    crate::cover::read::frame_view(&state.conn(), &id)
}

/// What a full recompute would change, changing nothing.
///
/// The dry run is the whole reason a mass restate is safe to offer: a profile
/// whose `derive` roles are wrong would otherwise silently rewrite the status
/// of every work in the workspace.
#[tauri::command]
pub fn status_drift(state: State<'_, AppState>) -> Result<Vec<work::status::Change>> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let config = profile::config_for(&conn, &profile_id)?;
    work::status::drift(&conn, &config, &profile_id)
}

/// Apply what [`status_drift`] reported.
#[tauri::command]
pub fn resync_statuses(state: State<'_, AppState>) -> Result<Vec<work::status::Change>> {
    actions::work::resync_statuses(&state.conn())
}

#[tauri::command]
pub fn unpin_status(state: State<'_, AppState>, id: String) -> Result<Work> {
    actions::work::unpin_status(&state.conn(), &id)
}

#[tauri::command]
pub fn pin_tier(
    state: State<'_, AppState>,
    id: String,
    tier: String,
    reason: String,
) -> Result<Work> {
    actions::work::pin_tier(&state.conn(), &id, &tier, &reason)
}

#[tauri::command]
pub fn unpin_tier(state: State<'_, AppState>, id: String) -> Result<Work> {
    actions::work::unpin_tier(&state.conn(), &id)
}

/// Move a work to the trash. Returns the entry id, which is what an undo
/// needs. Nothing in the app deletes outright, so an undo is always
/// available and a confirmation never is.
#[tauri::command]
pub fn delete_work(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Work, &id)
}

#[tauri::command]
pub fn delete_works(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<actions::work::Discarded> {
    actions::work::discard(&state.conn(), &ids)
}

#[tauri::command]
pub fn set_works_status(
    state: State<'_, AppState>,
    work_ids: Vec<String>,
    status: String,
) -> Result<BulkOutcome> {
    actions::work::set_status(&state.conn(), &work_ids, &status)
}

/// Raise a mark on the chosen works, or take it off them (v0.139).
#[tauri::command]
pub fn mark_works(
    state: State<'_, AppState>,
    work_ids: Vec<String>,
    mark: String,
    raised: bool,
) -> Result<BulkOutcome> {
    actions::work::mark(&state.conn(), &work_ids, &mark, raised)
}

/// Give the chosen works that have no code in `field` the next codes, in the
/// order they were made (ADR 0059).
#[tauri::command]
pub fn number_works(
    state: State<'_, AppState>,
    field: String,
    work_ids: Vec<String>,
) -> Result<BulkOutcome> {
    actions::work::number(&state.conn(), &field, &work_ids)
}

/// Tags in use on works, for completing the next one. Separate from a note's
/// tags: offering "reference" while tagging a song would be the app guessing
/// at a connection nobody made.
#[tauri::command]
pub fn work_tags(state: State<'_, AppState>) -> Result<Vec<(String, i64)>> {
    let conn = state.conn();
    work::tags(&conn, &active(&conn)?)
}

#[tauri::command]
pub fn catalogue(state: State<'_, AppState>) -> Result<Vec<ScoredWork>> {
    let conn = state.conn();
    score::catalogue(&conn, &active(&conn)?)
}

/// The vibe one work shows - its own, or the one it takes from what it was
/// made from (v0.169): the card's header asks for this and not the catalogue.
#[tauri::command]
pub fn shown_vibe(state: State<'_, AppState>, id: String) -> Result<Option<work::ShownVibe>> {
    work::shown_vibe(&state.conn(), &id)
}

/// What every work holds of its media, for the catalogue's filters a batch
/// is chosen by (v0.155).
#[tauri::command(async)]
pub fn works_media(
    state: State<'_, AppState>,
) -> Result<std::collections::BTreeMap<String, work::media::WorkMedia>> {
    let conn = state.conn();
    work::media::of_profile(&conn, &active(&conn)?)
}

/// How many works of each kind hold something in each form the kind may have
/// - a storyboard, a cover - for the editor that switches them (v1.40).
#[tauri::command(async)]
pub fn forms_held(
    state: State<'_, AppState>,
) -> Result<std::collections::BTreeMap<String, work::forms::FormsHeld>> {
    let conn = state.conn();
    work::forms::held(&conn, &active(&conn)?)
}

/// The number beside each of a work's tabs, in one answer.
#[tauri::command]
pub fn card_counts(state: State<'_, AppState>, work_id: String) -> Result<card::Counts> {
    card::counts(&state.conn(), &work_id)
}

/// A work's history on one axis - versions, scores, what was made from it
/// and when it went out, and the journal's lines no row holds (ADR 0056).
#[tauri::command]
pub fn work_timeline(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<Vec<work::timeline::Moment>> {
    work::timeline::of(&state.conn(), &work_id)
}

#[tauri::command]
pub fn clone_work(
    state: State<'_, AppState>,
    work_id: String,
    title: String,
) -> Result<crate::clone::Cloned> {
    actions::work::clone(&state.conn(), &work_id, &title)
}
