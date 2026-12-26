//! What plugins say of a work before it goes out (v1.40, ADR 0218).

use tauri::{AppHandle, State};

use super::plugins::{count_quota, followed, ready};
use crate::error::{Error, Result};
use crate::plugin::{self, Invocation, manifest::Target};
use crate::plugin_check::{self, CheckAnswer, CheckAsked};
use crate::state::AppState;

/// What each checking command has said of a work, and whether it still holds.
/// Runs nothing.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn work_checks(
    state: State<'_, AppState>,
    work_id: String,
    asked: Vec<CheckAsked>,
) -> Result<Vec<CheckAnswer>> {
    plugin_check::answers(&state.conn(), &work_id, &asked)
}

/// Ask one command about a work, and keep what it says with what it was made
/// of. A plugin that fails is kept as failed, and not asked again until
/// something changes; one that could not be run at all, or was stopped, is
/// not.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn run_check(
    app: AppHandle,
    state: State<'_, AppState>,
    work_id: String,
    asked: CheckAsked,
    run: String,
    language: Option<String>,
) -> Result<CheckAnswer> {
    let ready = ready(&state, &asked.plugin, &asked.command)?;
    // Taken before the run: what changes while it goes on is not in its answer.
    let (stamp, subject) = {
        let conn = state.conn();
        let work =
            crate::work::get(&conn, &work_id)?.ok_or_else(|| Error::not_found("work", &work_id))?;
        let config = crate::profile::config_for(&conn, &work.profile_id)?;
        (
            plugin_check::stamp(&conn, &config, &work, &asked)?,
            crate::actions::plugin::subject(&conn, Target::Check, &work_id)?,
        )
    };
    if let Some(stamp) = stamp {
        let outcome = followed(
            &app,
            &run,
            &ready,
            &Invocation {
                command: &asked.command,
                target: Target::Check,
                subject,
                settings: ready.settings.clone(),
                language: plugin::language_of(language.as_deref()),
                fetch: None,
                folders: Some(plugin::publish::Folders::of(
                    state.app_dir(),
                    &ready.executable,
                    &state.space_id(),
                )?),
            },
        );
        let conn = state.conn();
        match outcome {
            Ok(outcome) => {
                count_quota(&state, &ready.executable, outcome.quota.as_ref());
                plugin_check::keep(&conn, &work_id, &asked, &stamp, Ok(&outcome.checks))?;
            }
            Err(cause) if of_the_work(&cause) => {
                plugin_check::keep(&conn, &work_id, &asked, &stamp, Err(&cause.reason()))?;
            }
            Err(cause) => return Err(cause),
        }
    }
    let conn = state.conn();
    plugin_check::answers(&conn, &work_id, std::slice::from_ref(&asked))?
        .pop()
        .ok_or_else(|| Error::not_found("work", &work_id))
}

/// Whether a run failed over the work it was handed - the plugin said so, fell
/// over or was too long about it - rather than over itself, its service or the
/// person who stopped it: the first will be the same tomorrow.
fn of_the_work(cause: &Error) -> bool {
    cause.refusal().is_some_and(|refusal| {
        matches!(
            refusal.code,
            "plugin.reported" | "plugin.failed" | "plugin.badReply" | "plugin.timedOut"
        )
    })
}
