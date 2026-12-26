//! Plugins: executables beside the workspace that act on a release or a work,
//! and what the window keeps for each of them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::actions;
use crate::actions::plugin::{Destination, FileSubject};
use crate::error::{Error, Result};
use crate::news::{self, Found, Shelf};
use crate::notices::Source;
use crate::plugin::{self, Outcome, Progress, manifest::Plugin, manifest::Target};
use crate::profile::config::Label;
use crate::state::AppState;

/// The event a running plugin's progress reaches the window by.
pub const PROGRESS_EVENT: &str = "plugin-progress";

/// The runs going on now, by the id the window gave each, with the flag that
/// stops one. Memory only: a run does not outlive the application - a window
/// closed while one goes hides instead (v0.107), and the run goes on.
static RUNNING: LazyLock<Mutex<HashMap<String, Arc<AtomicBool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// How many plugin commands are going, for the count of what keeps the
/// application busy ([`super::activity`]).
pub fn running_count() -> usize {
    RUNNING.lock().map_or(0, |running| running.len())
}

/// Where plugins are looked for: the application's directory, not a space's -
/// a plugin is installed on this machine, whatever space is open.
pub(super) fn plugin_directory(state: &AppState) -> std::path::PathBuf {
    state.app_dir().to_path_buf()
}

/// Everything installed under the plugin naming convention, usable or not,
/// with what the window keeps for each. Off the main thread: every plugin found
/// is started to ask what it is.
#[tauri::command(async)]
pub fn list_plugins(state: State<'_, AppState>) -> Result<Vec<Plugin>> {
    let mut plugins = plugin::discover(&plugin_directory(&state));
    plugin::settings::fill_in(&state.conn(), &mut plugins)?;
    // A secret set on this machine shows as set, never as itself (v0.155).
    for one in &mut plugins {
        let kept = plugin::settings::secrets(state.app_dir(), &one.executable);
        let Some(manifest) = one.manifest.as_ref() else {
            continue;
        };
        let secret: Vec<String> = manifest
            .settings
            .iter()
            .filter(|setting| setting.secret)
            .map(|setting| setting.key.clone())
            .collect();
        for key in secret {
            if kept.contains_key(&key) {
                one.settings
                    .insert(key, Value::String(plugin::settings::SET_SECRET.into()));
            } else {
                one.settings.remove(&key);
            }
        }
    }
    Ok(plugins)
}

/// Where a plugin is put to be found, made if it is not there yet: the person
/// asking is about to put one there.
#[tauri::command(async)]
pub fn plugins_folder(state: State<'_, AppState>) -> Result<String> {
    let folder = plugin_directory(&state).join("plugins");
    std::fs::create_dir_all(&folder)?;
    Ok(folder.display().to_string())
}

/// Turn a plugin on or off.
#[tauri::command]
pub fn set_plugin_enabled(
    state: State<'_, AppState>,
    executable: String,
    enabled: bool,
) -> Result<()> {
    plugin::settings::set_enabled(&state.conn(), &executable, enabled)?;
    // A cloud's queue stalled on this plugin being off tries again now
    // (v0.261), not after its rest.
    if enabled {
        crate::cloud::stall::lift();
        super::cloud::wake();
    }
    Ok(())
}

/// Set one setting of a plugin, or put it back to the plugin's default with
/// nothing. Off the main thread: the plugin is asked what its settings are.
#[tauri::command(async)]
pub fn set_plugin_setting(
    state: State<'_, AppState>,
    executable: String,
    key: String,
    value: Option<Value>,
) -> Result<()> {
    let found =
        plugin::find(&plugin_directory(&state), &executable).ok_or_else(|| missing(&executable))?;
    let manifest = found.manifest.as_ref().ok_or_else(|| {
        Error::refused("plugin.unusable")
            .param("plugin", executable.as_str())
            .param(
                "reason",
                found.reason.clone().map(Value::from).unwrap_or_default(),
            )
    })?;
    // A secret is kept on this machine, outside the space (v0.155): what the
    // database held of it before is let go.
    if manifest
        .settings
        .iter()
        .any(|setting| setting.key == key && setting.secret)
    {
        if value.as_ref().and_then(Value::as_str) == Some(plugin::settings::SET_SECRET) {
            return Ok(());
        }
        plugin::settings::set_secret(state.app_dir(), &executable, &key, value)?;
        return plugin::settings::set_value(&state.conn(), &executable, manifest, &key, None);
    }
    plugin::settings::set_value(&state.conn(), &executable, manifest, &key, value)
}

/// One line of a run's progress, as the window hears it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PluginProgress {
    /// The run, as the window named it.
    pub run: String,
    #[serde(flatten)]
    pub progress: Progress,
}

/// What a run ended with, for the window to say.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PluginReply {
    /// The plugin's own words, when it said any.
    pub message: Option<String>,
    /// The fields it returned (v0.176): merged into the row it ran on, and
    /// handed back either way - a run on files has no row to keep them in,
    /// and the window reads a measure from here.
    #[ts(type = "Record<string, unknown>")]
    pub meta: Map<String, Value>,
    /// The files it says it made.
    pub files: Vec<String>,
    /// The one of them that is now the work's finished file - found by the
    /// kind's rule or chosen for it - when one is.
    pub finished: Option<String>,
    /// The message holding the score it proposed, when it proposed one.
    pub proposed_score: Option<String>,
    /// The takes it offered to choose from (v0.155), waiting on the work or
    /// the trial it ran on since v0.231 - until one is kept or let go.
    pub takes: Vec<crate::take::Take>,
    /// How many pictures a picture generator set beside the cover (v0.158).
    pub pictures: usize,
    /// What the run spent of its service's allowance (v0.155).
    pub quota: Option<plugin::PluginQuota>,
}

impl PluginReply {
    /// Whether the run left something to look at, not only words.
    fn made(&self) -> bool {
        self.finished.is_some()
            || self.pictures > 0
            || !self.takes.is_empty()
            || !self.files.is_empty()
    }
}

/// The refusal a run stopped by hand comes back with.
const CANCELLED: &str = "plugin.cancelled";

/// Let the window play the takes a run offers where they lie (v0.178): those
/// files, and only those - a generator's takes sit in its own folder until
/// one is kept.
pub(super) fn let_play(app: &AppHandle, takes: &[crate::take::Take]) {
    for file in takes.iter().flat_map(|one| one.files.iter()) {
        if let Err(cause) = app.asset_protocol_scope().allow_file(file) {
            crate::log::warn(
                "plugin",
                &format!("the window may not play the take {file}: {cause}"),
            );
        }
    }
}

/// The length the takes of a run on `work_id` are held against, when there
/// are takes and the work says one.
fn length_for(
    state: &AppState,
    work_id: &str,
    takes: &[crate::take::Take],
) -> Result<Option<crate::matcher::TargetLength>> {
    if takes.is_empty() {
        return Ok(None);
    }
    Ok(crate::work::get(&state.conn(), work_id)?
        .as_ref()
        .and_then(crate::matcher::TargetLength::of))
}

/// A plugin found, on and able to run one of its commands, with what every
/// run of it is handed besides its subject.
pub(super) struct Ready {
    pub(super) executable: String,
    pub(super) path: std::path::PathBuf,
    /// What was set for it, the defaults of the rest, and its secrets.
    pub(super) settings: Map<String, Value>,
    /// The command's allowance.
    limit: std::time::Duration,
    /// The plugin and its version, as what it heard is credited.
    heard_by: String,
    /// What it says of the cloud it keeps files in: a storage plugin
    /// (v0.193, ADR 0113), and what it offers beyond the six commands.
    pub(super) storage: Option<plugin::manifest::Storage>,
    /// What it says of the platform it puts releases out on (v0.224, ADR
    /// 0124), and what it offers beyond `publish`.
    pub(super) publish: Option<plugin::manifest::Publish>,
    /// It works at a service under the person's own account (v0.240).
    pub(super) account: bool,
}

/// A plugin named that is not beside kilna. A refusal, said with the
/// plugin's name: as "not found" it read as a file gone in a cloud's queue
/// (v0.261), when what was gone was the program that carries it.
fn missing(executable: &str) -> Error {
    Error::refused("plugin.notInstalled").param("plugin", executable)
}

/// The plugin named, ready to run `command` - or why it cannot be.
pub(super) fn ready(state: &AppState, executable: &str, command: &str) -> Result<Ready> {
    ready_in(state, &state.space_id(), executable, command)
}

/// The same for a space that need not be the open one: whether a plugin is on,
/// and what is set for it, is each space's own.
pub(super) fn ready_in(
    state: &AppState,
    space: &str,
    executable: &str,
    command: &str,
) -> Result<Ready> {
    let found =
        plugin::find(&plugin_directory(state), executable).ok_or_else(|| missing(executable))?;
    if !found.usable {
        return Err(Error::refused("plugin.unusable")
            .param("plugin", executable)
            .param("reason", found.reason.map(Value::from).unwrap_or_default()));
    }
    let kept = plugin::settings::kept(&*super::desk::to_read(state, space)?, executable)?;
    if !kept.enabled {
        return Err(Error::refused("plugin.turnedOff").param("plugin", executable));
    }
    let mut settings = found
        .manifest
        .as_ref()
        .map_or_else(Map::new, |manifest| manifest.values(&kept.settings));
    // The secrets kept on this machine join the settings the plugin is
    // handed, and only there (v0.155).
    settings.extend(plugin::settings::secrets(state.app_dir(), executable));
    let limit = found
        .manifest
        .as_ref()
        .and_then(|manifest| manifest.commands.iter().find(|one| one.key == command))
        .map_or(plugin::PLUGIN_TIMEOUT, plugin::manifest::Command::allowance);
    let heard_by = match found.manifest.as_ref() {
        Some(manifest) => format!("{} {}", found.executable, manifest.version),
        None => found.executable.clone(),
    };
    let storage = found
        .manifest
        .as_ref()
        .and_then(|manifest| manifest.storage.clone());
    let publish = found
        .manifest
        .as_ref()
        .and_then(|manifest| manifest.publish.clone());
    let account = found
        .manifest
        .as_ref()
        .is_some_and(|manifest| manifest.account.is_some());
    Ok(Ready {
        executable: found.executable,
        path: std::path::PathBuf::from(found.path),
        settings,
        limit,
        heard_by,
        storage,
        publish,
        account,
    })
}

/// Run one invocation, followed: counted among what keeps the application
/// busy, its progress said as [`PROGRESS_EVENT`] under the `run` id the
/// window gave, and stopped at once when [`cancel_plugin`] names that id.
pub(super) fn followed(
    app: &AppHandle,
    run: &str,
    ready: &Ready,
    invocation: &plugin::Invocation<'_>,
) -> Result<Outcome> {
    followed_raw(
        app,
        run,
        &ready.path,
        ready.limit,
        &serde_json::to_vec(invocation)?,
    )
}

/// Run one call already written, followed as [`followed`] runs an
/// invocation: a publishing command (v0.224), whose shape is its own.
pub(super) fn followed_raw(
    app: &AppHandle,
    run: &str,
    path: &std::path::Path,
    limit: std::time::Duration,
    payload: &[u8],
) -> Result<Outcome> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut running) = RUNNING.lock() {
        running.insert(run.to_owned(), cancel.clone());
    }
    super::activity::announce(app);
    let mut on_progress = |progress: Progress| {
        let _ = app.emit(
            PROGRESS_EVENT,
            PluginProgress {
                run: run.to_owned(),
                progress,
            },
        );
    };
    let outcome = plugin::invoke_raw(
        path,
        payload,
        plugin::Run {
            limit,
            cancel: &cancel,
            on_progress: &mut on_progress,
        },
    );
    if let Ok(mut running) = RUNNING.lock() {
        running.remove(run);
    }
    super::activity::announce(app);
    outcome
}

/// Run a plugin command against a release or a work, and keep whatever it
/// returns in that row's fields.
///
/// The workspace is let go while the plugin runs: it is someone else's
/// executable, and the window must not wait on it for every other read. The
/// run takes as long as its command's allowance says, reports its progress as
/// [`PROGRESS_EVENT`] under the `run` id the window gave, and stops at once
/// when [`cancel_plugin`] names that id. `language` is the window's, which
/// the plugin is told to speak (v0.176).
#[tauri::command(async)]
#[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
pub fn run_plugin(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    command: String,
    target: Target,
    id: String,
    run: String,
    language: Option<String>,
) -> Result<PluginReply> {
    let space = state.space_id();
    let done = run_on_row(
        &app,
        &state,
        &executable,
        &command,
        target,
        &id,
        &run,
        language.as_deref(),
    );
    let work = match target {
        Target::Trial => crate::lab::trial::get(&state.conn(), &id)
            .ok()
            .flatten()
            .map(|trial| trial.work_id),
        _ => target.is_work().then_some(id),
    };
    if let Some(work) = work {
        ring(&app, &space, &work, done.as_ref().map(PluginReply::made));
    }
    done
}

/// Tell the bell how a run ended while nobody was at the window (v1.12):
/// what it made on a work, or that it failed. In front of the person the
/// screen has said it already, and a run stopped by hand is their own doing.
fn ring(app: &AppHandle, space: &str, work: &str, ended: std::result::Result<bool, &Error>) {
    let kind = match ended {
        Ok(true) => "made",
        Err(cause) if !matches!(cause, Error::Refused(reason) if reason.code == CANCELLED) => {
            "failed"
        }
        Ok(false) | Err(_) => return,
    };
    if !super::notices::is_away(app) {
        return;
    }
    let state = app.state::<AppState>();
    // Another space may have been opened since: the work is of the one the
    // run began in, and is not found in this one.
    if state.space_id() != space {
        return;
    }
    let title = crate::work::get(&state.conn(), work)
        .ok()
        .flatten()
        .map(|work| Label::One(work.title));
    let shelf = |kind| Shelf {
        source: Source::Builds,
        space,
        kind,
    };
    let rung = || -> Result<()> {
        let app = state.app();
        news::renew(&app, shelf(kind), &Found::new(work, title.clone()))?;
        if kind == "made" {
            news::drop_one(&app, shelf("failed"), work)?;
        }
        Ok(())
    };
    match rung() {
        Ok(()) => super::notices::changed(app),
        Err(cause) => crate::log::warn("plugin", &format!("the bell was not told: {cause}")),
    }
}

/// Run a command on a row and keep what it came to: [`run_plugin`] itself.
#[allow(clippy::too_many_arguments)]
fn run_on_row(
    app: &AppHandle,
    state: &AppState,
    executable: &str,
    command: &str,
    target: Target,
    id: &str,
    run: &str,
    language: Option<&str>,
) -> Result<PluginReply> {
    let ready = ready(state, executable, command)?;
    let subject = actions::plugin::subject(&state.conn(), target, id)?;
    // The variant the builder is handed, not the one worn when it is done: a
    // build takes a minute, and the short may be given another meanwhile.
    let wears = subject["short"]["variant"].as_str().map(str::to_owned);
    let outcome = followed(
        app,
        run,
        &ready,
        &plugin::Invocation {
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

    actions::plugin::keep(&state.conn(), target, id, &outcome.meta)?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    let candidates = outcome.candidates;
    let cover_pictures: Vec<String> = if target == Target::Cover {
        candidates
            .iter()
            .flat_map(|one| one.files.iter().cloned())
            .collect()
    } else {
        Vec::new()
    };
    // What a generator offered on a work or a trial waits there until one
    // is kept (v0.231, ADR 0130): a take that cost money at its service is
    // not left to a dialog that may be closed.
    let takes = match target {
        Target::Work => {
            let takes = offer_takes(state, &ready.executable, command, id, None, candidates)?;
            let_play(app, &takes);
            takes
        }
        Target::Trial => {
            let trial = crate::lab::trial::get(&state.conn(), id)?
                .ok_or_else(|| Error::not_found("trial", id))?;
            let takes = offer_takes(
                state,
                &ready.executable,
                command,
                &trial.work_id,
                Some(id),
                candidates,
            )?;
            let_play(app, &takes);
            takes
        }
        Target::Release
        | Target::Cuts
        | Target::Score
        | Target::Cover
        | Target::Import
        | Target::Export
        | Target::Check => Vec::new(),
    };
    let files = if target.is_work() && target != Target::Cover {
        actions::plugin::own_names(&state.conn(), id, outcome.files)?
    } else {
        outcome.files
    };
    let mut pictures = 0;
    let finished = if target == Target::Cover {
        // A picture generator's files are the cover's to choose from
        // (v0.158): every picture it made, its candidates' too, set beside
        // the cover.
        let media = state.media_dir()?;
        for file in files.iter().chain(cover_pictures.iter()) {
            if actions::plugin::keep_picture(&state.conn(), &media, id, file)? {
                pictures += 1;
            }
        }
        None
    } else if target.is_work() {
        actions::plugin::keep_files(&state.conn(), id, &files)?
    } else {
        None
    };
    if let (Some(file), Some(variant)) = (&finished, &wears) {
        crate::short::keep_build(&state.conn(), id, std::path::Path::new(file), variant)?;
    }
    if target == Target::Cuts {
        actions::plugin::keep_heard(&state.conn(), id, &ready.heard_by, &outcome.suggestions)?;
    }
    // Only where a judge is offered: a score from a command that is not one has
    // no tab waiting for it, and no one who asked.
    let proposed_score = match outcome.score {
        Some(marks) if target == Target::Score => Some(actions::plugin::keep_score(
            &state.conn(),
            id,
            executable,
            marks,
        )?),
        _ => None,
    };
    Ok(PluginReply {
        message: outcome.message,
        meta: outcome.meta,
        files,
        finished,
        proposed_score,
        takes,
        pictures,
        quota: outcome.quota,
    })
}

/// Put what a run offered on the work - or the trial of its board - it ran
/// on, as takes waiting to be kept.
fn offer_takes(
    state: &AppState,
    executable: &str,
    command: &str,
    work_id: &str,
    trial_id: Option<&str>,
    candidates: Vec<plugin::PluginCandidate>,
) -> Result<Vec<crate::take::Take>> {
    let news = candidates
        .into_iter()
        .map(|one| crate::take::NewTake::offered(work_id, trial_id, executable, command, one))
        .collect();
    actions::take::offer(&state.conn(), news)
}

/// Run a plugin command on files from disk rather than on a row (v0.176,
/// FR-15): the Tools screen's render of a picture and a track, into a work
/// or a file of the person's choosing, and its measure of the track.
///
/// The plugin is handed the files in a work's shape
/// ([`actions::plugin::files_subject`]) under the command's target, `work`.
/// What it returns as fields is kept nowhere - no row was its subject - and
/// comes back in the reply; a video made into a work becomes that work's
/// finished file as a render on the work would. Followed and stopped as
/// [`run_plugin`] is.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn run_plugin_on_files(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    command: String,
    files: FileSubject,
    run: String,
    language: Option<String>,
) -> Result<PluginReply> {
    let ready = ready(&state, &executable, &command)?;
    let subject = actions::plugin::files_subject(&state.conn(), &files)?;
    let outcome = followed(
        &app,
        &run,
        &ready,
        &plugin::Invocation {
            command: &command,
            target: Target::Work,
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
    )?;
    count_quota(&state, &ready.executable, outcome.quota.as_ref());
    // Takes wait on a work; a run into a file, or into nothing, has no row
    // to keep them on, and offers none.
    let (made, finished, takes) = match &files.into {
        Some(Destination::Work { id }) => {
            let made = actions::plugin::own_names(&state.conn(), id, outcome.files)?;
            let finished = actions::plugin::keep_files(&state.conn(), id, &made)?;
            let takes = offer_takes(
                &state,
                &ready.executable,
                &command,
                id,
                None,
                outcome.candidates,
            )?;
            let_play(&app, &takes);
            (made, finished, takes)
        }
        Some(Destination::File { .. }) | None => (outcome.files, None, Vec::new()),
    };
    Ok(PluginReply {
        message: outcome.message,
        meta: outcome.meta,
        files: made,
        finished,
        proposed_score: None,
        takes,
        pictures: 0,
        quota: outcome.quota,
    })
}

/// The month a run's spending is counted into, as this machine's calendar
/// says it.
fn this_month() -> String {
    crate::time::now().get(..7).unwrap_or_default().to_owned()
}

/// Count what a run said it spent; a file that cannot be written loses the
/// count, never the run.
pub(super) fn count_quota(state: &AppState, executable: &str, spent: Option<&plugin::PluginQuota>) {
    if let Some(spent) = spent {
        let _ = plugin::settings::count_quota(state.app_dir(), executable, &this_month(), spent);
    }
}

/// What each plugin's service was spent this month (v0.158), by executable.
#[tauri::command]
pub fn plugin_quotas(
    state: State<'_, AppState>,
) -> std::collections::BTreeMap<String, Vec<plugin::settings::PluginMonthQuota>> {
    plugin::settings::quotas(state.app_dir(), &this_month())
}

/// The takes offered on a work itself, and the length they are held against.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct WorkTakes {
    /// Oldest first, waiting and kept.
    pub takes: Vec<crate::take::Take>,
    /// How long the work is meant to run and the corridor a take fits within
    /// (v0.178), when the work's fields say a length.
    pub length: Option<crate::matcher::TargetLength>,
}

/// The takes offered on a work itself (v0.231), with the length they are
/// held against - read once, here, so the window parses no length and keeps
/// no corridor of its own. Their files may be played where they lie, after a
/// restart too.
#[tauri::command]
pub fn work_takes(
    app: AppHandle,
    state: State<'_, AppState>,
    work_id: String,
) -> Result<WorkTakes> {
    let takes = crate::take::for_work(&state.conn(), &work_id)?;
    let_play(&app, &takes);
    let length = length_for(&state, &work_id, &takes)?;
    Ok(WorkTakes { takes, length })
}

/// Keep a take (v0.155; v0.231, ADR 0130). One that is only at its service
/// is brought here first: its plugin is run again with what it asked to be
/// handed back as `fetch`, followed and stopped as any run, and what that
/// spends is counted. Then the take is kept with its files - on a work as a
/// run's answer is kept, its first file in the folder the finished one; on a
/// trial as the trial's takes. Nothing is kept when the fetch fails.
#[tauri::command(async)]
pub fn keep_take(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    run: String,
    language: Option<String>,
) -> Result<actions::take::Kept> {
    let found =
        crate::take::get(&state.conn(), &id)?.ok_or_else(|| Error::not_found("take", &id))?;
    if found.kept_at.is_some() {
        return Err(Error::refused("take.keptAlready").param("label", found.label));
    }
    let (files, meta) = match &found.fetch {
        None => (found.files.clone(), serde_json::Map::new()),
        Some(fetch) => {
            let ready = ready(&state, &found.plugin, &found.command)?;
            let (target, subject_id) = match &found.trial_id {
                Some(trial_id) => (Target::Trial, trial_id.clone()),
                None => (Target::Work, found.work_id.clone()),
            };
            let subject = actions::plugin::subject(&state.conn(), target, &subject_id)?;
            let outcome = followed(
                &app,
                &run,
                &ready,
                &plugin::Invocation {
                    command: &found.command,
                    target,
                    subject,
                    settings: ready.settings.clone(),
                    language: plugin::language_of(language.as_deref()),
                    fetch: Some(fetch.clone()),
                    folders: Some(plugin::publish::Folders::of(
                        state.app_dir(),
                        &ready.executable,
                        &state.space_id(),
                    )?),
                },
            )?;
            count_quota(&state, &ready.executable, outcome.quota.as_ref());
            if outcome.files.is_empty() {
                return Err(Error::refused("take.nothingFetched").param("label", found.label));
            }
            (outcome.files, outcome.meta)
        }
    };
    actions::take::keep(&state.conn(), &state.media_dir()?, &id, files, &meta)
}

/// Let a take go (v0.231): it is no longer offered. Undone with Ctrl+Z.
#[tauri::command]
pub fn dismiss_take(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::take::dismiss(&state.conn(), &id)
}

/// One work of a batch, as it ended.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PluginBatchItem {
    pub id: String,
    pub title: String,
    pub ok: bool,
    /// The plugin's words, or why it failed.
    pub message: Option<String>,
    pub files: Vec<String>,
}

/// What a batch did, work by work.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PluginBatchReport {
    pub items: Vec<PluginBatchItem>,
    /// Stopped before every work was run.
    pub cancelled: bool,
}

/// Run one plugin command over many works at once (v0.155, FR-21 21.3): a
/// render by a preset for every track of a month. Up to `parallelism` runs
/// at a time, one to four; what each returns is kept as a single run's is,
/// work by work, as it comes back. The batch is followed under the `batch` id
/// the window gave ([`crate::batch`], v0.178): each work waiting, running
/// with the last line its plugin wrote about itself, or ended - so the
/// dialog draws a line per work and "Running now" counts it. [`cancel_plugin`]
/// with that id stops what is running and what has not started.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
pub fn run_plugin_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    command: String,
    ids: Vec<String>,
    parallelism: u8,
    batch: String,
    language: Option<String>,
) -> Result<PluginBatchReport> {
    let Ready {
        path,
        settings,
        limit,
        ..
    } = ready(&state, &executable, &command)?;
    let language = plugin::language_of(language.as_deref());
    let space = state.space_id();
    let folders = Some(plugin::publish::Folders::of(
        state.app_dir(),
        &executable,
        &state.space_id(),
    )?);

    // Every subject read first, on this thread: the runs touch no database.
    // A work asked for twice is run once.
    let mut jobs = std::collections::VecDeque::new();
    let mut asked = Vec::new();
    for id in &ids {
        if asked.iter().any(|one: &crate::batch::Asked| one.key == *id) {
            continue;
        }
        let title = crate::work::get(&state.conn(), id)?
            .map(|work| work.title)
            .unwrap_or_default();
        let subject = actions::plugin::subject(&state.conn(), Target::Work, id)?;
        asked.push(crate::batch::Asked {
            key: id.clone(),
            work_id: Some(id.clone()),
            title: title.clone(),
        });
        jobs.push_back((id.clone(), title, subject));
    }
    let total = jobs.len();
    let followed = Arc::clone(state.batches());
    followed.open(
        &batch,
        crate::batch::BatchOf::Plugin {
            executable: executable.clone(),
            command: command.clone(),
        },
        asked,
    );
    let queue = Mutex::new(jobs);
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut running) = RUNNING.lock() {
        running.insert(batch.clone(), cancel.clone());
    }
    super::activity::announce(&app);

    let mut items = Vec::new();
    let (sender, results) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..usize::from(parallelism.clamp(1, 4)) {
            let sender = sender.clone();
            let (queue, cancel, path, settings, command, language, followed, batch, folders) = (
                &queue, &cancel, &path, &settings, &command, &language, &followed, &batch, &folders,
            );
            scope.spawn(move || {
                loop {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let next = queue.lock().ok().and_then(|mut left| left.pop_front());
                    let Some((id, title, subject)) = next else {
                        break;
                    };
                    followed.started(batch, &id);
                    // What the plugin writes about itself is the work's line
                    // in the batch: until v0.178 a batch dropped it.
                    let mut on_progress = |progress: Progress| {
                        followed.said(batch, &id, progress.message, progress.progress);
                    };
                    let outcome = plugin::invoke(
                        path,
                        &plugin::Invocation {
                            command,
                            target: Target::Work,
                            subject,
                            settings: settings.clone(),
                            language: language.clone(),
                            fetch: None,
                            folders: folders.clone(),
                        },
                        plugin::Run {
                            limit,
                            cancel,
                            on_progress: &mut on_progress,
                        },
                    );
                    if sender.send((id, title, outcome)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        for (id, title, outcome) in results {
            let kept = outcome.and_then(|mut outcome| {
                count_quota(&state, &executable, outcome.quota.as_ref());
                actions::plugin::keep(&state.conn(), Target::Work, &id, &outcome.meta)?;
                outcome.files = actions::plugin::own_names(&state.conn(), &id, outcome.files)?;
                actions::plugin::keep_files(&state.conn(), &id, &outcome.files)?;
                // A generator run over a month offers its takes on each
                // work, to be kept there one by one (v0.231): a batch used
                // to drop them.
                let candidates = std::mem::take(&mut outcome.candidates);
                let takes = offer_takes(&state, &executable, &command, &id, None, candidates)?;
                Ok((outcome, !takes.is_empty()))
            });
            match kept {
                Ok((outcome, offered)) => {
                    ring(&app, &space, &id, Ok(offered || !outcome.files.is_empty()));
                    followed.ended(
                        &batch,
                        &id,
                        crate::batch::End::Done(outcome.message.clone()),
                    );
                    items.push(PluginBatchItem {
                        id,
                        title,
                        ok: true,
                        message: outcome.message,
                        files: outcome.files,
                    });
                }
                // Stopped by hand: a plugin killed on the press reads as a
                // failure, and is not one.
                Err(_) if cancel.load(Ordering::SeqCst) => {
                    followed.ended(&batch, &id, crate::batch::End::Stopped);
                }
                Err(cause) => {
                    ring(&app, &space, &id, Err(&cause));
                    followed.ended(&batch, &id, crate::batch::End::Failed(cause.reason()));
                    items.push(PluginBatchItem {
                        id,
                        title,
                        ok: false,
                        message: Some(cause.to_string()),
                        files: Vec::new(),
                    });
                }
            }
        }
    });
    let cancelled = cancel.load(Ordering::SeqCst) && items.len() < total;
    // What never started is stopped: the batch is over either way.
    for (id, _, _) in queue
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        followed.ended(&batch, &id, crate::batch::End::Stopped);
    }
    if let Ok(mut running) = RUNNING.lock() {
        running.remove(&batch);
    }
    super::activity::announce(&app);
    Ok(PluginBatchReport { items, cancelled })
}

/// What a work's simple video is built from: its picture and its track
/// (v0.149) - what the Build tab previews and the renderer renders.
#[tauri::command]
pub fn build_sources(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<crate::build::BuildSources> {
    crate::build::sources(&state.conn(), &work_id)
}

/// How long the track at `path` plays, in seconds, as its own file says it
/// (v0.180): what the Build tab lays its timeline on when the window cannot
/// decode the track itself. `null` for a file that says nothing.
#[tauri::command(async)]
pub fn track_length(path: String) -> Option<f64> {
    crate::matcher::track_seconds(std::path::Path::new(&path))
}

/// The endings a simple video's picture and track can have (v0.176): what
/// the Tools screen offers to pick, and takes when dropped.
#[tauri::command]
pub fn build_endings() -> crate::build::Endings {
    crate::build::endings()
}

/// Stop a run the window started. A run already over is nothing to stop.
#[tauri::command]
pub fn cancel_plugin(run: String) {
    if let Ok(running) = RUNNING.lock()
        && let Some(cancel) = running.get(&run)
    {
        cancel.store(true, Ordering::SeqCst);
    }
}
