//! An experiment's board of trials (ADR 0061): what stands on it, a trial
//! written, heard, judged and varied, and what a kept one becomes.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use tauri::State;
use tauri::ipc::{InvokeBody, Request};

use crate::actions;
use crate::asset::{Asset, NewAsset};
use crate::error::{Error, Result};
use crate::lab::{NewTrial, Trial, TrialBoard, TrialPatch, Verdict};
use crate::state::AppState;
use crate::style_brick::{NewStyleBrick, StyleBrick};
use crate::trash::Entity;
use crate::work::Work;
use crate::work::version::Version;

/// The board of an experiment, every trial with what it became.
#[tauri::command]
pub fn trial_board(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<TrialBoard> {
    let board = crate::lab::trial::board(&state.conn(), &id)?;
    // A take a plugin offered with its files made is heard where they lie
    // (v0.231), as a work's is.
    let offered: Vec<crate::take::Take> = board
        .trials
        .iter()
        .flat_map(|card| card.offered.iter().cloned())
        .collect();
    super::plugins::let_play(&app, &offered);
    Ok(board)
}

/// Put a trial on a board: empty, written from the dictionary, or anything
/// the window composed.
#[tauri::command]
pub fn create_trial(state: State<'_, AppState>, trial: NewTrial) -> Result<Trial> {
    actions::trial::create(&state.conn(), trial)
}

/// Change a trial.
#[tauri::command]
pub fn update_trial(state: State<'_, AppState>, id: String, patch: TrialPatch) -> Result<Trial> {
    actions::trial::update(&state.conn(), &id, patch)
}

/// Give a series of a board another name.
#[tauri::command]
pub fn rename_trial_series(
    state: State<'_, AppState>,
    work_id: String,
    from: String,
    to: String,
) -> Result<()> {
    actions::trial::rename_series(&state.conn(), &work_id, &from, &to)
}

/// Put the trials of a series in the order the person dragged them into.
#[tauri::command]
pub fn arrange_trial_series(
    state: State<'_, AppState>,
    work_id: String,
    series: String,
    ids: Vec<String>,
) -> Result<()> {
    actions::trial::arrange_series(&state.conn(), &work_id, &series, &ids)
}

/// What a pasted take says of itself, beside its bytes.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PastedTake {
    trial_id: String,
    /// What to remember the file by.
    name: String,
}

/// The bytes a request carries. Where the webview's own protocol cannot take
/// the call - an old WebKit, or a page whose first call through it failed -
/// Tauri sends it as a message instead, and the bytes come as numbers.
fn bytes_of(body: &InvokeBody) -> Option<Cow<'_, [u8]>> {
    match body {
        InvokeBody::Raw(bytes) => Some(Cow::Borrowed(bytes)),
        InvokeBody::Json(numbers) => Vec::deserialize(numbers).ok().map(Cow::Owned),
    }
}

/// A sound pasted onto a trial as a take (v0.243). The window sends its bytes
/// as the body of the request and says whose it is in the `take` header: a
/// take runs to tens of megabytes, which as an argument would cross as a list
/// of numbers.
#[tauri::command(async)]
pub fn paste_trial_take(state: State<'_, AppState>, request: Request<'_>) -> Result<Asset> {
    let said = request
        .headers()
        .get("take")
        .and_then(|value| serde_json::from_slice::<PastedTake>(value.as_bytes()).ok())
        .ok_or_else(|| Error::Internal("a pasted take came without its trial".into()))?;
    let bytes = bytes_of(request.body())
        .ok_or_else(|| Error::Internal("a pasted take came without its bytes".into()))?;
    let media = state.media_dir()?;
    actions::asset::paste(
        &state.conn(),
        &media,
        &bytes,
        &said.name,
        NewAsset {
            trial_id: Some(said.trial_id),
            ..NewAsset::default()
        },
        None,
    )
}

/// Keep a trial, drop it, or take the verdict back (`null`).
#[tauri::command]
pub fn judge_trial(
    state: State<'_, AppState>,
    id: String,
    verdict: Option<Verdict>,
) -> Result<Trial> {
    actions::trial::judge(&state.conn(), &id, verdict)
}

/// A variation of a trial, with what is to move.
#[tauri::command]
pub fn vary_trial(
    state: State<'_, AppState>,
    id: String,
    angle: String,
    series: Option<String>,
) -> Result<Trial> {
    actions::trial::vary(&state.conn(), &id, &angle, series.as_deref())
}

/// A trial from a work's text in the role the lab keeps trials in: a song's
/// style, to be reworked.
#[tauri::command]
pub fn trial_from_version(
    state: State<'_, AppState>,
    work_id: String,
    version_id: String,
    series: String,
) -> Result<Trial> {
    actions::trial::from_version(&state.conn(), &work_id, &version_id, &series)
}

/// Take a trial off the board, into the trash.
#[tauri::command]
pub fn delete_trial(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Trial, &id)
}

/// Take a kept trial into a work, as a version beside its current one -
/// current only when asked.
#[tauri::command]
pub fn harvest_trial(
    state: State<'_, AppState>,
    id: String,
    work_id: String,
    label: Option<String>,
    make_current: Option<bool>,
) -> Result<Version> {
    actions::trial::harvest_into(
        &state.conn(),
        &id,
        &work_id,
        label.as_deref(),
        make_current.unwrap_or(false),
    )
}

/// Cut a phrase of the dictionary out of a kept trial.
#[tauri::command]
pub fn harvest_trial_phrase(
    state: State<'_, AppState>,
    id: String,
    brick: NewStyleBrick,
) -> Result<StyleBrick> {
    actions::trial::harvest_phrase(&state.conn(), &id, brick)
}

/// Make a new work of a kept trial.
#[tauri::command]
pub fn harvest_trial_work(
    state: State<'_, AppState>,
    id: String,
    kind: String,
    title: String,
) -> Result<Work> {
    actions::trial::harvest_work(&state.conn(), &id, &kind, &title)
}

/// An experiment made from a work, and the trial its text became.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct MadeExperiment {
    pub work: Work,
    /// The work's text as the first trial, when it had one.
    pub core: Option<Trial>,
}

/// Make an experiment that reworks a work: its newest text in the role the
/// lab keeps trials in is the first trial, in `series`.
#[tauri::command]
pub fn make_experiment(
    state: State<'_, AppState>,
    source_id: String,
    title: String,
    series: String,
) -> Result<MadeExperiment> {
    let (work, core) = actions::trial::experiment_from(&state.conn(), &source_id, &title, &series)?;
    Ok(MadeExperiment { work, core })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pasted take is the same bytes whichever way Tauri carried them.
    #[test]
    fn a_take_is_read_as_bytes_or_as_numbers() {
        let raw = InvokeBody::Raw(vec![1, 255]);
        let numbers = InvokeBody::Json(serde_json::json!([1, 255]));
        for body in [raw, numbers] {
            assert_eq!(bytes_of(&body).unwrap().as_ref(), [1, 255]);
        }
        let neither = InvokeBody::Json(serde_json::json!({ "bytes": "x" }));
        assert!(bytes_of(&neither).is_none());
    }
}
