//! The space's playlists against the channel's (v0.253, ADR 0148), through
//! the plugin the releases go out through.
//!
//! `read_channel_playlists` asks the plugin for the channel's playlists and
//! keeps the reading; `list_channel_playlists` says where it and the space
//! differ, from the reading alone. A person settles each difference one way:
//! `set_channel_playlists` has the plugin bring the channel to what stands
//! here, `take_channel_playlists` writes what stands there here. Nothing is
//! settled by itself.

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::active;
use super::plugins::{Ready, count_quota, followed_raw, ready};
use super::publish::{through, writable};
use crate::error::{Error, Result};
use crate::playlist::channel::{self, ChannelApart, Desired as PlaylistDesired, Reading, Space};
// Named as it crosses to the window, where `Settled` alone says nothing.
use crate::playlist::channel::Settled as PlaylistSettled;
use crate::plugin::publish::{self, Folders, Left};
use crate::plugin::{self, Outcome, PluginQuota};
use crate::state::AppState;
use crate::studio::StudioItem;

/// What reading the channel's playlists, or changing them, came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ChannelRun {
    /// How many playlists were read, or brought to what stands here.
    pub playlists: usize,
    /// What was not read or not done, and why, in the plugin's words.
    pub left: Vec<Left>,
    /// Why the plugin stopped before the end: `quota` - the platform's
    /// allowance is spent for now, and the rest can be asked for again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stop: Option<String>,
    /// What the plugin said, in the window's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    /// What the run spent of the platform's allowance.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quota: Option<PluginQuota>,
    /// How the playlists it changed stood there before, to be put back
    /// (v1.9.2). One it made is not among them: kilna deletes nothing there.
    pub before: Vec<PlaylistDesired>,
}

impl ChannelRun {
    fn of(playlists: usize, outcome: Outcome) -> Self {
        Self {
            playlists,
            left: outcome.left,
            stop: outcome.stop,
            message: outcome.message,
            quota: outcome.quota,
            before: Vec::new(),
        }
    }
}

/// Where the space's playlists and each channel's read so far differ: one
/// answer per plugin that read its channel.
#[tauri::command]
pub fn list_channel_playlists(state: State<'_, AppState>) -> Result<Vec<ChannelApart>> {
    let conn = state.conn();
    channel::apart(&conn, &active(&conn)?)
}

/// Read the channel's playlists through `executable`, and keep what was read
/// in place of the reading before. A playlist of kilna's that keeps no page
/// and was found there takes the page it has.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn read_channel_playlists(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<ChannelRun> {
    let errand = Errand::begin(
        &app,
        &state,
        publish::PLAYLISTS,
        &executable,
        &today,
        &run,
        language.as_deref(),
    )?;
    let playlists = {
        let conn = state.conn();
        let kept = crate::playlist::list(&conn, &active(&conn)?)?;
        kept.iter()
            .map(|one| serde_json::json!({ "id": one.id, "title": one.title, "url": one.url }))
            .collect::<Vec<_>>()
    };
    let subject = serde_json::json!({ "releases": errand.releases, "playlists": playlists });
    let outcome = errand.ask(subject)?;
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let reading = Reading {
        plugin: executable,
        read_at: crate::time::now(),
        playlists: outcome.playlists.clone(),
        prices: outcome.prices.clone(),
    };
    channel::keep_reading(&conn, &profile_id, &reading)?;
    keep_pages(&conn, &profile_id, &reading)?;
    Ok(ChannelRun::of(reading.playlists.len(), outcome))
}

/// Have `executable` bring the channel's playlists to what stands here, as
/// far as `asked` goes, and keep how they stand after.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn set_channel_playlists(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    asked: Vec<PlaylistSettled>,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<ChannelRun> {
    let errand = Errand::begin(
        &app,
        &state,
        publish::SET_PLAYLISTS,
        &executable,
        &today,
        &run,
        language.as_deref(),
    )?;
    let (wanted, before) = {
        let conn = state.conn();
        let profile_id = active(&conn)?;
        let reading = read_before(&conn, &profile_id, &executable)?;
        let space = Space::read(&conn, &profile_id, &executable)?;
        let wanted: Vec<PlaylistDesired> = asked
            .iter()
            .filter_map(|one| channel::desired(&space, &reading, one))
            .collect();
        let before = channel::stood(&space, &reading, &wanted);
        (wanted, before)
    };
    bring(&state, &executable, &errand, &wanted, before)
}

/// Put playlists back on the channel as they stood before kilna changed them
/// there (v1.9.2): `before` is what that change answered.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn restore_channel_playlists(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    before: Vec<PlaylistDesired>,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<ChannelRun> {
    let errand = Errand::begin(
        &app,
        &state,
        publish::SET_PLAYLISTS,
        &executable,
        &today,
        &run,
        language.as_deref(),
    )?;
    // Only what is there still: without its page the plugin would make it.
    let wanted: Vec<PlaylistDesired> = before.into_iter().filter(|one| one.url.is_some()).collect();
    bring(&state, &executable, &errand, &wanted, Vec::new())
}

/// Have the plugin bring the channel's playlists to `wanted`, and keep how
/// they stand after. `before` is answered for the ones it did.
fn bring(
    state: &AppState,
    executable: &str,
    errand: &Errand<'_>,
    wanted: &[PlaylistDesired],
    before: Vec<PlaylistDesired>,
) -> Result<ChannelRun> {
    if wanted.is_empty() {
        return Ok(ChannelRun::of(0, Outcome::default()));
    }
    let subject = serde_json::json!({ "releases": errand.releases, "playlists": wanted });
    let outcome = errand.ask(subject)?;
    let conn = state.conn();
    let profile_id = active(&conn)?;
    channel::learn(&conn, &profile_id, executable, &outcome.playlists, None)?;
    let reading = read_before(&conn, &profile_id, executable)?;
    keep_pages(&conn, &profile_id, &reading)?;
    let before = before
        .into_iter()
        .filter(|one| {
            let url = one.url.as_ref();
            outcome.playlists.iter().any(|done| Some(&done.url) == url)
        })
        .collect();
    Ok(ChannelRun {
        before,
        ..ChannelRun::of(outcome.playlists.len(), outcome)
    })
}

/// Write what stands on the channel here, as far as `asked` goes, as one
/// gesture: how many playlists were written. From the last reading: nothing
/// is asked of the platform.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn take_channel_playlists(
    state: State<'_, AppState>,
    executable: String,
    asked: Vec<PlaylistSettled>,
) -> Result<usize> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let reading = read_before(&conn, &profile_id, &executable)?;
    let space = Space::read(&conn, &profile_id, &executable)?;
    Ok(crate::actions::playlist::take(&conn, &space, &reading, &asked)?.len())
}

/// The last reading through `plugin`, or a refusal: the channel is read
/// before it is settled with.
fn read_before(conn: &Connection, profile_id: &str, plugin: &str) -> Result<Reading> {
    channel::reading(conn, profile_id, plugin)?
        .ok_or_else(|| Error::refused("playlist.channelNotRead"))
}

/// The releases of the open space that go out through `executable` and have
/// their link: out, or booked there to go out.
fn linked(conn: &Connection, executable: &str, today: &str) -> Result<Vec<StudioItem>> {
    let mut items = through(conn, executable, today)?;
    items.retain(|item| {
        item.release
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty())
    });
    Ok(items)
}

/// Give each playlist found on the channel the page it has there, where it
/// keeps none or one the channel no longer has.
pub(super) fn keep_pages(conn: &Connection, profile_id: &str, reading: &Reading) -> Result<()> {
    let space = Space::read(conn, profile_id, &reading.plugin)?;
    let found = channel::pages(&space, reading);
    if !found.is_empty() {
        crate::actions::playlist::keep_pages(conn, &found)?;
    }
    Ok(())
}

/// One question to a plugin about the channel's playlists. The space is let
/// go while the plugin runs, and what it said is kept only in the space it
/// was asked for.
struct Errand<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    command: &'static str,
    ready: Ready,
    space: String,
    run: &'a str,
    language: Option<&'a str>,
    /// The releases of the space that are videos there.
    releases: Vec<StudioItem>,
}

impl<'a> Errand<'a> {
    fn begin(
        app: &'a AppHandle,
        state: &'a AppState,
        command: &'static str,
        executable: &str,
        today: &str,
        run: &'a str,
        language: Option<&'a str>,
    ) -> Result<Self> {
        writable(state)?;
        let ready = ready(state, executable, command)?;
        let offered = ready.publish.as_ref();
        if !offered.is_some_and(|publish| publish.offers(command)) {
            return Err(Error::refused("publish.notOffered")
                .param("plugin", executable)
                .param("command", command));
        }
        let releases = linked(&state.conn(), executable, today)?;
        Ok(Self {
            app,
            state,
            command,
            ready,
            space: state.space_id(),
            run,
            language,
            releases,
        })
    }

    fn ask(&self, subject: serde_json::Value) -> Result<Outcome> {
        let executable = &self.ready.executable;
        let folders = Folders::of(self.state.app_dir(), executable, &self.space)?;
        let payload = publish::payload(
            self.command,
            subject,
            &self.ready.settings,
            &folders,
            plugin::language_of(self.language).as_deref(),
        )?;
        let limit = publish::SORTING;
        let outcome = followed_raw(self.app, self.run, &self.ready.path, limit, &payload)?;
        count_quota(self.state, executable, outcome.quota.as_ref());
        if self.state.space_id() != self.space {
            return Err(Error::refused("publish.readElsewhere"));
        }
        Ok(outcome)
    }
}
