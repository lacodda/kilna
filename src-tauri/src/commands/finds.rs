//! Bringing in and taking out through a plugin (v1.40, ADR 0217).

use serde::Serialize;
use tauri::{AppHandle, State};

use super::active;
use super::plugins::{count_quota, followed, ready};
use crate::error::Result;
use crate::exchange::finds::{self, ChosenFind, Find, FindsKept};
use crate::plugin::{self, Found, Invocation, Outcome, manifest::Target, publish::Left};
use crate::state::AppState;

/// What an importing plugin read, before it is held against the space.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PluginRead {
    pub found: Vec<Found>,
    /// What it could not read, and why, in its words.
    pub left: Vec<Left>,
    pub message: Option<String>,
}

/// What a plugin found, held against the space.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct FindsSurvey {
    /// What a new work becomes when its row names no kind: the one asked
    /// with, or the one kilna took to be meant.
    pub kind: Option<String>,
    pub finds: Vec<Find>,
}

/// What an exporting plugin left behind it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PluginWrote {
    /// The files it says it made.
    pub files: Vec<String>,
    pub message: Option<String>,
}

/// Run an importing command: what it found in `place` - the file or the
/// folder the person chose - or at its service, for a command that needs
/// none. Nothing is written. Followed and stopped as any run is.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn read_through_plugin(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    command: String,
    place: Option<String>,
    run: String,
    language: Option<String>,
) -> Result<PluginRead> {
    let outcome = run_on_the_space(
        &app,
        &state,
        (&executable, &command, Target::Import),
        serde_json::json!({ "place": place }),
        &run,
        language.as_deref(),
    )?;
    Ok(PluginRead {
        found: outcome.found,
        left: outcome.left,
        message: outcome.message,
    })
}

/// Hold what a plugin found against the open space: whose each row is, and
/// what bringing it in would do. `kind` is what a new work becomes when its
/// row names no kind; asked with none, kilna says which it takes to be meant.
/// Writes nothing.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn survey_finds(
    state: State<'_, AppState>,
    found: Vec<Found>,
    kind: Option<String>,
) -> Result<FindsSurvey> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let kind = match kind {
        Some(kind) => Some(kind),
        None => finds::kind_for(&conn, &profile_id, &found)?,
    };
    Ok(FindsSurvey {
        finds: finds::read(&conn, &profile_id, kind.as_deref(), found)?,
        kind,
    })
}

/// Bring in the rows the person ticked, as one gesture.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn bring_finds(
    state: State<'_, AppState>,
    executable: String,
    chosen: Vec<ChosenFind>,
    kind: Option<String>,
) -> Result<FindsKept> {
    finds::bring(&state.conn(), &executable, kind.as_deref(), &chosen)
}

/// Run an exporting command: hand it the works of the space, to write in
/// `place` or at its service.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn write_through_plugin(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    command: String,
    place: Option<String>,
    run: String,
    language: Option<String>,
) -> Result<PluginWrote> {
    let subject = crate::actions::plugin::works_subject(&state.conn(), place.as_deref())?;
    let outcome = run_on_the_space(
        &app,
        &state,
        (&executable, &command, Target::Export),
        subject,
        &run,
        language.as_deref(),
    )?;
    Ok(PluginWrote {
        files: outcome.files,
        message: outcome.message,
    })
}

/// Run a command that is about the space rather than a row of it.
fn run_on_the_space(
    app: &AppHandle,
    state: &AppState,
    (executable, command, target): (&str, &str, Target),
    subject: serde_json::Value,
    run: &str,
    language: Option<&str>,
) -> Result<Outcome> {
    let ready = ready(state, executable, command)?;
    let outcome = followed(
        app,
        run,
        &ready,
        &Invocation {
            command,
            target,
            subject,
            settings: ready.settings.clone(),
            language: plugin::language_of(language),
            fetch: None,
            folders: Some(plugin::publish::Folders::of(
                state.app_dir(),
                &ready.executable,
                &state.space_id(),
            )?),
        },
    )?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    Ok(outcome)
}
