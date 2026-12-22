//! The releases' pinned comments, put up through the plugin they go out
//! through (v0.229, ADR 0128).
//!
//! The plugin is asked twice. `look_pins` hands it the releases of the open
//! space that are out through it, and it says which pinned comment is not up
//! there as the release's words now say it - one to post, one to change in
//! place - and which is up already; nothing is written there, and what the
//! plugin keeps of the found ones is kept here at once. `put_pins` hands it
//! the ones the person ticked, and it puts each up or changes it, saying
//! what it keeps of each release, which is kept as one gesture.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::desk;
use super::numbers::is_counted;
use super::plugins::{count_quota, followed_raw, ready_in};
use super::publish::{through, writable};
use crate::error::{Error, Result};
use crate::plugin::manifest::Target;
use crate::plugin::publish::{self, Folders, Left, Pin};
use crate::plugin::{self, Outcome, PluginQuota};
use crate::state::AppState;
use crate::studio::StudioItem;

/// What a look may say of a pinned comment.
const LOOKED: [&str; 3] = ["post", "change", "found"];

/// What putting them up may say of one.
const PUT: [&str; 2] = ["posted", "changed"];

/// A release's pinned comment, as the plugin said it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct PinnedComment {
    /// The release, by its id.
    pub release: String,
    /// What goes out: its work's title.
    pub title: String,
    /// `post`, `change` or `found` when looked for; `posted` or `changed`
    /// once put up.
    pub how: String,
    /// The words it says, or will.
    pub text: String,
    /// The channel's comment there, as the plugin names it: handed back with
    /// the choice to change it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub comment: Option<String>,
    /// What the comment to change says there now.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub was: Option<String>,
    /// Where it stands there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
}

/// A pinned comment the person chose to put up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PinChoice {
    pub release: String,
    /// `post` or `change`, as the look said it.
    pub how: String,
    /// The comment to change, as the look named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub comment: Option<String>,
}

/// What looking for the pinned comments, or putting them up, came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PinsRun {
    /// How many releases the plugin was handed.
    pub releases: usize,
    /// The pinned comments it named, in its order.
    pub pins: Vec<PinnedComment>,
    /// How many releases had what the plugin keeps of them kept.
    pub kept: u32,
    /// What it could not look at or put up, and why, in its words.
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

/// Look for the releases of the open space out through `executable` whose
/// pinned comment is not up there as written. Nothing is written there.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn look_pins(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<PinsRun> {
    writable(&state)?;
    pins_run(
        &app,
        &state,
        &Ask {
            space: &state.space_id(),
            executable: &executable,
            today: &today,
            from: None,
            language: language.as_deref(),
        },
        None,
        &run,
    )
}

/// Put up the pinned comments the person chose, through `executable`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn put_pins(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    today: String,
    chosen: Vec<PinChoice>,
    run: String,
    language: Option<String>,
) -> Result<PinsRun> {
    if chosen.is_empty() {
        return Err(Error::refused("publish.nothingChosen"));
    }
    writable(&state)?;
    pins_run(
        &app,
        &state,
        &Ask {
            space: &state.space_id(),
            executable: &executable,
            today: &today,
            from: None,
            language: language.as_deref(),
        },
        Some(&chosen),
        &run,
    )
}

/// Whose pinned comments, and through what.
pub(super) struct Ask<'a> {
    pub space: &'a str,
    pub executable: &'a str,
    pub today: &'a str,
    /// Only of the releases that went out on this day or later.
    pub from: Option<&'a str>,
    pub language: Option<&'a str>,
}

/// Look for pinned comments, or put up the `chosen` ones: the window's run and
/// the background's.
pub(super) fn pins_run(
    app: &AppHandle,
    state: &AppState,
    ask: &Ask<'_>,
    chosen: Option<&[PinChoice]>,
    run: &str,
) -> Result<PinsRun> {
    let Ask {
        space, executable, ..
    } = *ask;
    let ready = ready_in(state, space, executable, publish::PINS)?;
    if !ready
        .publish
        .as_ref()
        .is_some_and(|publish| publish.offers(publish::PINS))
    {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", executable)
            .param("command", publish::PINS));
    }
    let items: Vec<StudioItem> =
        through(&*desk::to_read(state, space)?, &ready.executable, ask.today)?
            .into_iter()
            .filter(is_counted)
            .filter(|item| ask.from.is_none_or(|from| went_out_since(item, from)))
            .collect();
    let folders = Folders::of(state.app_dir(), &ready.executable, space)?;
    let mut subject = serde_json::json!({ "releases": items });
    if let Some(chosen) = chosen {
        subject["act"] = serde_json::to_value(chosen)?;
    }
    let payload = publish::payload(
        publish::PINS,
        subject,
        &ready.settings,
        &folders,
        plugin::language_of(ask.language).as_deref(),
    )?;
    let outcome = followed_raw(app, run, &ready.path, publish::PINNING, &payload)?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    let said = if chosen.is_some() {
        &PUT[..]
    } else {
        &LOOKED[..]
    };
    kept(
        &*desk::to_write(state, space)?,
        &items,
        &ready.executable,
        said,
        outcome,
    )
}

/// Whether a release went out on `from` or later.
pub(super) fn went_out_since(item: &StudioItem, from: &str) -> bool {
    item.release
        .released_at
        .as_deref()
        .and_then(|at| at.get(..10))
        .is_some_and(|day| day >= from)
}

/// Keep what the plugin keeps of each release it named, as one gesture, and
/// say its pinned comments as the window shows them. One under a release it
/// was not handed, or said in a way this step does not take, is passed over.
fn kept(
    conn: &rusqlite::Connection,
    items: &[StudioItem],
    executable: &str,
    said: &[&str],
    outcome: Outcome,
) -> Result<PinsRun> {
    let mut pins: Vec<(Pin, String)> = Vec::new();
    for pin in outcome.pins {
        let Some(item) = items.iter().find(|item| item.release.id == pin.release) else {
            crate::log::warn(
                "pins",
                &format!(
                    "{executable} named release {}, which it was not handed",
                    pin.release
                ),
            );
            continue;
        };
        if !said.contains(&pin.how.as_str()) {
            crate::log::warn(
                "pins",
                &format!("{executable} said a pinned comment is {:?}", pin.how),
            );
            continue;
        }
        pins.push((pin, item.work_title.clone()));
    }
    let kept = crate::db::unit::named(conn, "keepPins", |conn| {
        let mut kept = 0;
        for (pin, _) in pins.iter().filter(|(pin, _)| !pin.meta.is_empty()) {
            let mut own = serde_json::Map::new();
            own.insert(
                executable.to_owned(),
                serde_json::Value::Object(pin.meta.clone()),
            );
            crate::actions::plugin::keep(conn, Target::Release, &pin.release, &own)?;
            kept += 1;
        }
        Ok(kept)
    })?;
    Ok(PinsRun {
        releases: items.len(),
        pins: pins
            .into_iter()
            .map(|(pin, title)| PinnedComment {
                release: pin.release,
                title,
                how: pin.how,
                text: pin.text,
                comment: pin.comment,
                was: pin.was,
                url: pin.url,
            })
            .collect(),
        kept,
        left: outcome.left,
        message: outcome.message,
        quota: outcome.quota,
    })
}

#[cfg(test)]
mod tests;
