//! A release's numbers read by the plugin its door goes out through (v0.227,
//! ADR 0126).
//!
//! The plugin is handed the releases that are out through it with their
//! links, and says what the platform counts of each. A number belongs to
//! its release by the release's own link, so nothing is guessed and nothing
//! waits for the person: what was read is kept at once, beside the readings
//! before it (ADR 0100), as one gesture one undo takes back. kilna keeps the
//! keys it knows - the ones the platform's export has - and says what was
//! left out.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::plugins::{count_quota, followed_raw, ready};
use super::publish::{through, writable};
use crate::actions::record::Stood;
use crate::error::{Error, Result};
use crate::plugin::publish::{self, Folders, Left};
use crate::plugin::{self, Outcome, PluginQuota};
use crate::state::AppState;
use crate::studio::StudioItem;

/// What reading the numbers came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct NumbersRead {
    /// How many releases the plugin was handed.
    pub releases: usize,
    /// How many were given numbers.
    pub kept: u32,
    /// The ones closed, opened or taken down since they were last read.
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

/// Read the numbers of the open space's releases that are out through
/// `executable` - of `release` alone, when one is named - and keep them.
///
/// The space is let go while the plugin runs, and the run is followed under
/// the `run` id the window gave; what it read is kept only in the space it
/// was read for.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn refresh_numbers(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    release: Option<String>,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<NumbersRead> {
    writable(&state)?;
    let space = state.space_id();
    let ready = ready(&state, &executable, publish::NUMBERS)?;
    if !ready
        .publish
        .as_ref()
        .is_some_and(|publish| publish.offers(publish::NUMBERS))
    {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", executable)
            .param("command", publish::NUMBERS));
    }
    let items: Vec<StudioItem> = through(&state.conn(), &ready.executable, &today)?
        .into_iter()
        .filter(|item| is_counted(item) && release.as_ref().is_none_or(|id| *id == item.release.id))
        .collect();
    if items.is_empty() {
        return Ok(NumbersRead {
            releases: 0,
            kept: 0,
            changed: Vec::new(),
            left: Vec::new(),
            message: None,
            quota: None,
        });
    }
    let folders = Folders::of(state.app_dir(), &ready.executable, &space)?;
    let payload = publish::payload(
        publish::NUMBERS,
        serde_json::json!({ "releases": items }),
        &ready.settings,
        &folders,
        plugin::language_of(language.as_deref()).as_deref(),
    )?;
    let outcome = followed_raw(&app, &run, &ready.path, publish::COUNTING, &payload)?;
    count_quota(&state, &ready.executable, outcome.quota.as_ref());
    if state.space_id() != space {
        return Err(Error::refused("publish.readElsewhere"));
    }
    kept(&state.conn(), &items, &ready.executable, outcome, &today)
}

/// Whether a release has numbers to read: it is out and there still, and has
/// its link - the releases a platform's comments can be under, too.
pub(super) fn is_counted(item: &StudioItem) -> bool {
    !item.release.is_gone() && is_linked(item)
}

/// Whether a release is out with its link: one a platform can be asked of,
/// taken down since or not.
pub(super) fn is_linked(item: &StudioItem) -> bool {
    item.release.status == crate::release::RELEASED
        && item
            .release
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty())
}

/// Keep what a plugin's `numbers` said of the releases it was handed, under
/// the keys a release's numbers are kept by.
fn kept(
    conn: &Connection,
    items: &[StudioItem],
    executable: &str,
    outcome: Outcome,
    today: &str,
) -> Result<NumbersRead> {
    let mut readings: Vec<(String, BTreeMap<String, f64>)> = Vec::new();
    for one in &outcome.numbers {
        if !items.iter().any(|item| item.release.id == one.release) {
            crate::log::warn(
                "numbers",
                &format!(
                    "{executable} read release {}, which it was not handed",
                    one.release
                ),
            );
            continue;
        }
        let (known, unknown): (BTreeMap<String, f64>, BTreeMap<String, f64>) = one
            .numbers()
            .into_iter()
            .partition(|(key, _)| crate::analytics::is_number(key));
        if !unknown.is_empty() {
            let keys: Vec<&str> = unknown.keys().map(String::as_str).collect();
            crate::log::warn(
                "numbers",
                &format!(
                    "{executable} said numbers kilna does not keep: {}",
                    keys.join(", ")
                ),
            );
        }
        readings.push((one.release.clone(), known));
    }
    let borrowed: Vec<(&str, &BTreeMap<String, f64>)> = readings
        .iter()
        .map(|(id, numbers)| (id.as_str(), numbers))
        .collect();
    // Who can see them comes with the numbers, when the plugin says it
    // (v0.249): the same videos, read once, kept in the same gesture.
    let seen = super::availability::openness(items, executable, &outcome.availability, today);
    let (kept, changed) = crate::db::unit::named(conn, "keepReadings", |conn| {
        let kept = crate::actions::analytics::keep_readings(conn, &borrowed, executable)?;
        let changed = crate::actions::record::openness(conn, &seen)?;
        Ok((kept, changed))
    })?;
    Ok(NumbersRead {
        releases: items.len(),
        kept,
        changed,
        left: outcome.left,
        message: outcome.message,
        quota: outcome.quota,
    })
}

#[cfg(test)]
mod tests;
