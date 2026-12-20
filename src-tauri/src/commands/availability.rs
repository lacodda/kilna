//! Who can still see what went out (v0.249, ADR 0144): read on its platform,
//! and changed there, through the plugin its door goes out through.
//!
//! `check_availability` hands the plugin the releases that are out through it
//! and keeps what changed: a video closed in the platform's own studio is
//! closed here too. `change_availability` asks it to open or close one, and
//! keeps the state it says the release stands in after. Neither takes
//! anything down for good: a deleted video is deleted there, by its owner,
//! and kilna only says so.

use serde::Serialize;
use tauri::{AppHandle, State};

use super::numbers::is_linked;
use super::plugins::{count_quota, followed_raw, ready};
use super::publish::{through, writable};
use crate::actions::record::{self, Openness, Stood};
use crate::error::{Error, Result};
use crate::plugin::publish::{self, Folders, Left, Open};
use crate::plugin::{self, Outcome, PluginQuota};
// Named as it crosses to the window, where `Closed` alone says nothing.
use crate::release::Closed as ReleaseClosed;
use crate::state::AppState;
use crate::studio::StudioItem;

/// What reading, or changing, who can see the releases came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct AvailabilityRead {
    /// How many releases the plugin was handed.
    pub releases: usize,
    /// How many it answered for.
    pub read: usize,
    /// The ones that stand another way than was kept.
    pub changed: Vec<Stood>,
    /// What it could not read, and why, in the plugin's words.
    pub left: Vec<Left>,
    /// What the plugin said, in the window's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    /// What the run spent of the platform's allowance.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quota: Option<PluginQuota>,
}

/// Read who can see the open space's releases that are out through
/// `executable` - `release` alone, when one is named - and keep what changed.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn check_availability(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    release: Option<String>,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<AvailabilityRead> {
    asked(
        &app,
        &state,
        &Errand {
            command: publish::AVAILABILITY,
            executable: &executable,
            release: release.as_deref(),
            give: None,
            today: &today,
            run: &run,
            language: language.as_deref(),
        },
    )
}

/// Open `release` on its platform, leave it to those who have its link, or
/// close it, and keep how it stands after, with the person's `reason`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub fn change_availability(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    release: String,
    closed: Option<ReleaseClosed>,
    reason: Option<String>,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<AvailabilityRead> {
    if closed == Some(ReleaseClosed::Deleted) {
        return Err(Error::refused("publish.neverDeletes"));
    }
    asked(
        &app,
        &state,
        &Errand {
            command: publish::SET_AVAILABILITY,
            executable: &executable,
            release: Some(&release),
            give: Some((closed, reason)),
            today: &today,
            run: &run,
            language: language.as_deref(),
        },
    )
}

/// One question to a plugin about who can see its releases.
struct Errand<'a> {
    command: &'static str,
    executable: &'a str,
    /// One release alone; every one that is out, otherwise.
    release: Option<&'a str>,
    /// The state to give it, and why, when it is to be changed.
    give: Option<(Option<ReleaseClosed>, Option<String>)>,
    today: &'a str,
    run: &'a str,
    language: Option<&'a str>,
}

/// Ask, and keep what came back. The space is let go while the plugin runs;
/// what it read is kept only in the space it was read for.
fn asked(app: &AppHandle, state: &AppState, errand: &Errand<'_>) -> Result<AvailabilityRead> {
    writable(state)?;
    let space = state.space_id();
    let ready = ready(state, errand.executable, errand.command)?;
    if !ready
        .publish
        .as_ref()
        .is_some_and(|publish| publish.offers(errand.command))
    {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", errand.executable)
            .param("command", errand.command));
    }
    let items: Vec<StudioItem> = through(&state.conn(), &ready.executable, errand.today)?
        .into_iter()
        .filter(|item| is_linked(item) && errand.release.is_none_or(|id| id == item.release.id))
        .collect();
    let Some(first) = items.first() else {
        return Ok(AvailabilityRead {
            releases: 0,
            read: 0,
            changed: Vec::new(),
            left: Vec::new(),
            message: None,
            quota: None,
        });
    };
    let (subject, limit) = match &errand.give {
        None => (serde_json::json!({ "releases": items }), publish::OBSERVING),
        Some((closed, _)) => (
            serde_json::json!({ "release": first, "state": word_of(*closed) }),
            publish::CLOSING,
        ),
    };
    let folders = Folders::of(state.app_dir(), &ready.executable, &space)?;
    let payload = publish::payload(
        errand.command,
        subject,
        &ready.settings,
        &folders,
        plugin::language_of(errand.language).as_deref(),
    )?;
    let outcome = followed_raw(app, errand.run, &ready.path, limit, &payload)?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    if state.space_id() != space {
        return Err(Error::refused("publish.readElsewhere"));
    }
    let reason = errand.give.as_ref().and_then(|(_, reason)| reason.clone());
    kept(
        &state.conn(),
        &items,
        &ready.executable,
        outcome,
        errand.today,
        reason,
    )
}

/// The word a plugin is given for a state.
fn word_of(closed: Option<ReleaseClosed>) -> &'static str {
    match closed {
        None => "open",
        Some(ReleaseClosed::Unlisted) => "unlisted",
        Some(ReleaseClosed::Private) => "private",
        Some(ReleaseClosed::Deleted) => "deleted",
    }
}

/// Keep what a plugin said of who can see the releases it was handed, the
/// person's `reason` over its own.
fn kept(
    conn: &rusqlite::Connection,
    items: &[StudioItem],
    executable: &str,
    outcome: Outcome,
    today: &str,
    reason: Option<String>,
) -> Result<AvailabilityRead> {
    let mut seen = openness(items, executable, &outcome.availability, today);
    if let Some(reason) = reason.filter(|reason| !reason.trim().is_empty()) {
        for (_, said) in &mut seen {
            said.reason = Some(reason.trim().to_owned());
        }
    }
    let changed = record::openness(conn, &seen)?;
    Ok(AvailabilityRead {
        releases: items.len(),
        read: seen.len(),
        changed,
        left: outcome.left,
        message: outcome.message,
        quota: outcome.quota,
    })
}

/// What a plugin said of who can see the releases, as kilna keeps it. A
/// release it was not handed, or a word kilna does not know, is passed over.
pub(super) fn openness(
    items: &[StudioItem],
    executable: &str,
    said: &[Open],
    today: &str,
) -> Vec<(String, Openness)> {
    said.iter()
        .filter_map(|one| {
            let handed = items.iter().any(|item| item.release.id == one.release);
            let Some(closed) = ReleaseClosed::read(&one.state).filter(|_| handed) else {
                crate::log::warn(
                    "publish",
                    &format!(
                        "{executable} said release {} is `{}`: passed over",
                        one.release, one.state
                    ),
                );
                return None;
            };
            Some((
                one.release.clone(),
                Openness {
                    closed,
                    since: None,
                    seen: today.to_owned(),
                    reason: one.reason.clone(),
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
