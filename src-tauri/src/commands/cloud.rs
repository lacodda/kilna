//! A space's files in its cloud, from the window (v0.193, ADR 0113).
//!
//! The window asks for files to go up or come down; they wait in the space's
//! queue, and one runner carries them one at a time, through the storage
//! plugin the space names. The runner holds the space only to read a
//! transfer and to write down what was done - never while bytes move - and
//! says each change as [`CLOUD_EVENT`], and how far the file in hand is as
//! [`CLOUD_PROGRESS_EVENT`].
//!
//! Every write here is to this machine's record of the cloud and its queue,
//! never to the space's log: none of it is a gesture a replay rebuilds.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use super::active;
use crate::cloud::carry::{self, Following};
use crate::cloud::marks::{self, WorkCloud};
use crate::cloud::queue::{self, Direction, Transfer};
use crate::cloud::stall;
use crate::cloud::stock::{self, Stock};
use crate::cloud::storage::{self, FileStorage};
use crate::cloud::tidy;
use crate::cloud::{files_under, place_of, record};
use crate::error::{Error, Result};
use crate::folder;
use crate::plugin::Progress;
use crate::plugin::storage::{Keeper, MOVE, PRUNE, asking};
use crate::state::AppState;

/// Said whenever a transfer is asked for, begins, ends or fails, and when
/// what the cloud holds is read again.
pub const CLOUD_EVENT: &str = "cloud:changed";

/// Said as the file in hand moves: its transfer's id and how far along.
pub const CLOUD_PROGRESS_EVENT: &str = "cloud:progress";

/// The transfer in hand: its id, how far along, and the flag that stops it.
struct InHand {
    id: String,
    share: Option<f64>,
    cancel: Arc<AtomicBool>,
}

static IN_HAND: Mutex<Option<InHand>> = Mutex::new(None);

/// How long the runner rests when nothing waits, before it looks again by
/// itself.
const REST: Duration = Duration::from_secs(60);

/// How often the runner looks for releases whose files must come back
/// before they go out (v0.201, task 3207).
const DUE_EVERY: Duration = Duration::from_secs(10 * 60);

/// The space the runner last looked at for releases due, and when.
static DUE_LOOKED: Mutex<Option<(PathBuf, Instant)>> = Mutex::new(None);

/// How long after a space is opened its new files are first looked for
/// (v0.261): what the window opens on comes first.
const NEW_FIRST: Duration = Duration::from_secs(90);

/// How often the files of a space that sends its new ones are looked at
/// whole: what came by other ways than kilna - a render, a download.
const NEW_EVERY: Duration = Duration::from_secs(3 * 60 * 60);

/// How long after the last file kilna brings in they are looked at: a
/// batch of twenty is asked in one go.
const BROUGHT_SETTLE: Duration = Duration::from_secs(20);

/// How long a storage may take to answer when it is only being tried.
const CHECKING: Duration = Duration::from_secs(60);

/// When the space's files are next looked at whole, and whether it sent its
/// new files when last looked: turned on, it looks at once.
struct NewLook {
    space: PathBuf,
    next: Instant,
    on: bool,
}

static NEW_LOOK: Mutex<Option<NewLook>> = Mutex::new(None);

/// The space whose whole media folder was last looked at and left nothing
/// behind, nothing called off since: what lets the title bar say that
/// everything is in the cloud once the queue is empty, rather than only
/// that nothing waits.
static SETTLED: Mutex<Option<PathBuf>> = Mutex::new(None);

fn settle(space: Option<&Path>) {
    if let Ok(mut settled) = SETTLED.lock() {
        *settled = space.map(Path::to_path_buf);
    }
}

fn settled(space: &Path) -> bool {
    SETTLED
        .lock()
        .is_ok_and(|settled| settled.as_deref() == Some(space))
}

/// Whether a transfer is under way: what keeps the window from closing
/// without a word.
pub fn running_count() -> usize {
    IN_HAND.lock().map_or(0, |held| usize::from(held.is_some()))
}

/// Have the runner look for a transfer now, not at its next round.
fn nudge() {
    queue::call_runner();
}

/// Have the runner look for a transfer now: one asked from outside the
/// cloud's own commands - a picture written as WebP replacing its copy.
pub fn wake() {
    nudge();
}

fn rest() {
    queue::rest(REST);
}

fn told(app: &AppHandle) {
    let _ = app.emit(CLOUD_EVENT, ());
}

/// A refusal as the window reads one, to be kept on a failed transfer.
fn kept(error: &Error) -> serde_json::Value {
    serde_json::to_value(error).unwrap_or_else(|_| serde_json::json!(error.to_string()))
}

/// Start the runner. Called once, at setup.
pub fn start(app: &AppHandle) {
    queue::tell_with({
        let app = app.clone();
        move || told(&app)
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut woken: Option<PathBuf> = None;
        loop {
            match step(&app, &mut woken) {
                Ok(true) => {}
                Ok(false) | Err(_) => rest(),
            }
        }
    });
}

/// A transfer read from the space, ready to be carried.
struct Taken {
    job: carry::Job,
    plugin: String,
    /// The cloud it goes to, as the records name it.
    place: String,
    freed: crate::profile::config::Freed,
    profile_id: String,
    space: PathBuf,
    preview: Option<String>,
}

/// Carry the next transfer, when one waits. Whether one was taken: the
/// runner looks for the next at once, and rests otherwise.
fn step(app: &AppHandle, woken: &mut Option<PathBuf>) -> Result<bool> {
    let state = app.state::<AppState>();
    // A space opened for reading only - held by another machine - is left
    // as it is: its transfers go when it is this machine's again.
    if state.held_by().is_some() {
        return Ok(false);
    }
    let space = state.path();
    if look_for_new(&state, &space) {
        told(app);
    }
    let taken = {
        let conn = state.conn();
        if woken.as_ref() != Some(&space) {
            // What was under way when kilna stopped, or when this space was
            // last left, waits again.
            queue::wake(&conn)?;
            *woken = Some(space.clone());
        }
        let profile_id = active(&conn)?;
        if crate::cloud::place::settle(
            &conn,
            &profile_id,
            &crate::profile::config_for(&conn, &profile_id)?,
        )? {
            told(app);
        }
        if ask_due(&state, &conn, &space, &profile_id) {
            told(app);
        }
        // Held still: what waits keeps waiting, and is asked for as before.
        // Stalled - nothing could carry a file - it rests a while too.
        if queue::paused(&conn, &profile_id)? || stall::holds(&space) {
            return Ok(false);
        }
        let Some(transfer) = queue::next(&conn, &profile_id)? else {
            return Ok(false);
        };
        let at = crate::time::now();
        let config = crate::profile::config_for(&conn, &profile_id)?;
        let cloud = config.files().cloud;
        let prepared = (|| -> Result<(String, carry::Job)> {
            let (plugin, folder) = cloud
                .place()
                .ok_or_else(|| Error::refused("cloud.noPlace"))?;
            let root =
                folder::root(&conn, &profile_id)?.ok_or_else(|| Error::refused("folder.noRoot"))?;
            let job = carry::job(
                &conn,
                &profile_id,
                Path::new(&root),
                &folder,
                transfer.clone(),
            )?;
            Ok((plugin.to_owned(), job))
        })();
        let (plugin, job) = match prepared {
            Ok(prepared) => prepared,
            // No place to carry to: no file is failed for it.
            Err(error) if stall::the_carriers(&error) => {
                stall::stall(&space, &error);
                drop(conn);
                told(app);
                return Ok(false);
            }
            Err(error) => {
                queue::fail(&conn, &transfer.id, &kept(&error), &at)?;
                drop(conn);
                told(app);
                return Ok(true);
            }
        };
        queue::start(&conn, &transfer.id, &at)?;
        let name = marks::preview_name(&job.placed.key);
        let preview = marks::preview_path(&state.media_dir()?, &name)
            .is_file()
            .then_some(name);
        Taken {
            job,
            plugin,
            place: crate::cloud::place::name_of(&config),
            freed: cloud.freed,
            profile_id,
            space: space.clone(),
            preview,
        }
    };
    told(app);
    let id = taken.job.transfer.id.clone();
    let carried = carry_one(app, &state, &taken);
    let conn = state.conn();
    // Another space opened while it went: the transfer stays under way in
    // its own space, and is woken there and asked of the cloud again.
    if state.path() != taken.space {
        return Ok(true);
    }
    // The space was set to another cloud meanwhile (v1.26): what was carried
    // is no record of that one. Asked for still, it goes there from the start.
    let config = crate::profile::config_for(&conn, &taken.profile_id)?;
    if crate::cloud::place::name_of(&config) != taken.place {
        queue::put_back(&conn, &id)?;
        drop(conn);
        told(app);
        return Ok(true);
    }
    let at = crate::time::now();
    // Stopped once the file was there already: what the cloud holds is
    // written down - it is so - and nothing is freed on the word of a
    // transfer no longer asked for.
    let mut job = taken.job.clone();
    if queue::get(&conn, &id)?.is_none() {
        job.transfer.free = false;
    }
    let bin = |path: &Path| trash::delete(path).map_err(|cause| cause.to_string());
    let finished = carried.and_then(|carried| {
        carry::finish(
            &conn,
            &taken.profile_id,
            &job,
            carried,
            taken.freed,
            &bin,
            taken.preview.as_deref(),
            &at,
        )
    });
    match finished {
        Ok(_) => {
            queue::done(&conn, &id)?;
            stall::lift();
            // A file freed with no picture drawn - a clip the window could
            // not open - may be drawn by the one its cloud keeps (v0.221).
            if job.transfer.free && taken.preview.is_none() {
                super::cloud_pictures::refresh();
            }
        }
        // Asked for no longer, its row is gone already; stopped by a pause,
        // it waits again, from the start.
        Err(error)
            if error
                .refusal()
                .is_some_and(|r| r.code == "plugin.cancelled") =>
        {
            queue::put_back(&conn, &id)?;
        }
        // Nothing could carry it - the plugin missing, its account signed
        // out, the cloud full: it waits again, and the queue rests.
        Err(error) if stall::the_carriers(&error) => {
            queue::put_back(&conn, &id)?;
            stall::stall(&taken.space, &error);
        }
        Err(error) => queue::fail(&conn, &id, &kept(&error), &at)?,
    }
    drop(conn);
    told(app);
    Ok(true)
}

/// Ask the cloud for the files of releases about to go out, once the space
/// is opened and every [`DUE_EVERY`] after. Whether anything was asked for.
/// A failure is said in the log and tried again next time: it must not stop
/// the queue.
fn ask_due(state: &AppState, conn: &rusqlite::Connection, space: &Path, profile_id: &str) -> bool {
    let Ok(mut looked) = DUE_LOOKED.lock() else {
        return false;
    };
    if looked
        .as_ref()
        .is_some_and(|(at, when)| at == space && when.elapsed() < DUE_EVERY)
    {
        return false;
    }
    *looked = Some((space.to_path_buf(), Instant::now()));
    drop(looked);
    let at = crate::time::now();
    let asked = (|| -> Result<Vec<String>> {
        let config = crate::profile::config_for(conn, profile_id)?;
        crate::cloud::due::ask(conn, &config, profile_id, &state.media_dir()?, &at, &at)
    })();
    match asked {
        Ok(asked) => !asked.is_empty(),
        Err(cause) => {
            crate::log::warn("cloud", &format!("could not ask for releases due: {cause}"));
            false
        }
    }
}

/// Ask up the files of a space that sends its new ones (v0.261): those
/// kilna brought in a moment ago, and the whole media folder once the space
/// is opened and every [`NEW_EVERY`] after - sooner when a file was left
/// because it was still being written. Read off the space's connection: a
/// year of files takes a moment to walk. Whether anything was asked for. A
/// failure is said in the log and tried again next time: it must not stop
/// the queue.
fn look_for_new(state: &AppState, space: &Path) -> bool {
    let brought = crate::cloud::send_new::take_brought(BROUGHT_SETTLE);
    let looked = (|| -> Result<bool> {
        let (profile_id, root, folder, hidden, on) = {
            let conn = state.conn();
            let profile_id = active(&conn)?;
            let config = crate::profile::config_for(&conn, &profile_id)?;
            let files = config.files();
            let Some((_, folder)) = files.cloud.place() else {
                return Ok(false);
            };
            let folder = folder.to_owned();
            let Some(root) = folder::root(&conn, &profile_id)? else {
                return Ok(false);
            };
            (
                profile_id,
                PathBuf::from(root),
                folder,
                files.hidden,
                files.cloud.send_new,
            )
        };
        let whole = {
            let Ok(mut look) = NEW_LOOK.lock() else {
                return Ok(false);
            };
            let now = Instant::now();
            let seen = look.as_ref().filter(|look| look.space == space);
            let due = match seen {
                None => {
                    *look = Some(NewLook {
                        space: space.to_path_buf(),
                        next: now + NEW_FIRST,
                        on,
                    });
                    false
                }
                Some(seen) => on && (!seen.on || now >= seen.next),
            };
            if let Some(look) = look.as_mut() {
                look.on = on;
                if due {
                    look.next = now + NEW_EVERY;
                }
            }
            due
        };
        if !on {
            return Ok(false);
        }
        let hidden_name = |path: &Path| {
            path.file_name().is_some_and(|name| {
                crate::profile::config::is_hidden(&name.to_string_lossy(), &hidden)
            })
        };
        let brought: Vec<_> = brought
            .into_iter()
            .filter(|path| !hidden_name(path))
            .filter_map(|path| crate::file_index::stand_of(&path).map(|stand| (path, stand)))
            .collect();
        let walked = if whole {
            files_under(&root, &hidden)
        } else {
            Vec::new()
        };
        if brought.is_empty() && walked.is_empty() {
            if whole {
                settle(Some(space));
            }
            return Ok(false);
        }
        let now = std::time::SystemTime::now();
        let at = crate::time::now();
        let conn = state.conn();
        // The space changed while the folder was walked: this look is not its.
        if state.path() != space {
            return Ok(false);
        }
        let send_new = crate::cloud::send_new::ask;
        let mut asked = send_new(
            &conn,
            &profile_id,
            &root,
            &folder,
            &brought,
            false,
            now,
            &at,
        )?;
        let walked = send_new(&conn, &profile_id, &root, &folder, &walked, true, now, &at)?;
        asked.count += walked.count;
        if whole {
            settle((walked.fresh == 0).then_some(space));
        }
        if walked.fresh > 0
            && let Ok(mut look) = NEW_LOOK.lock()
            && let Some(look) = look.as_mut()
        {
            // What was still being written is looked at again soon.
            look.next = look
                .next
                .min(Instant::now() + crate::cloud::send_new::QUIET);
        }
        Ok(asked.count > 0)
    })();
    match looked {
        Ok(asked) => asked,
        Err(cause) => {
            crate::log::warn("cloud", &format!("could not look for new files: {cause}"));
            false
        }
    }
}

/// The space's plugin, ready to keep files - or why it cannot: a plugin
/// that says nothing of a storage is asked nothing of one.
pub(super) fn keeper(
    state: &AppState,
    plugin: &str,
    command: &str,
) -> Result<super::plugins::Ready> {
    let ready = super::plugins::ready(state, plugin, command)?;
    if ready.storage.is_none() {
        return Err(Error::refused("cloud.notStorage").param("plugin", plugin));
    }
    Ok(ready)
}

/// Move the file through the space's plugin, followed: stopped by
/// [`cloud_cancel`], its progress said as it comes.
fn carry_one(app: &AppHandle, state: &AppState, taken: &Taken) -> Result<carry::Carried> {
    let moving = taken.job.transfer.direction == Direction::Move;
    let ready = keeper(state, &taken.plugin, if moving { MOVE } else { "put" })?;
    // A plugin written before v0.257 moves nothing: the move waits, failed
    // with why, until a newer one is there to be asked again.
    if moving
        && !ready
            .storage
            .as_ref()
            .is_some_and(|storage| storage.offers(MOVE))
    {
        return Err(Error::refused("cloud.cannotMove").param("plugin", taken.plugin.clone()));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut held) = IN_HAND.lock() {
        *held = Some(InHand {
            id: taken.job.transfer.id.clone(),
            share: None,
            cancel: Arc::clone(&cancel),
        });
    }
    super::activity::announce(app);
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: taken.job.transfer.language.as_deref(),
    };
    let mut said = Instant::now();
    let mut on_progress = |progress: Progress| {
        let Some(share) = progress.progress else {
            return;
        };
        if let Ok(mut held) = IN_HAND.lock()
            && let Some(held) = held.as_mut()
        {
            held.share = Some(share);
        }
        // A bar moved twice a second is a bar that moves; more is noise
        // across the bridge.
        if said.elapsed() >= Duration::from_millis(500) || share >= 1.0 {
            said = Instant::now();
            let _ = app.emit(
                CLOUD_PROGRESS_EVENT,
                serde_json::json!({ "id": taken.job.transfer.id, "share": share }),
            );
        }
    };
    let mut following = Following {
        cancel: &cancel,
        on_progress: &mut on_progress,
    };
    let carried = carry::carry(&keeper, &taken.job, &mut following);
    // The folder a copy left is tidied once the copy is where it belongs; one
    // that stays is untidy and no more, so a failure is only written down.
    if carried.is_ok()
        && ready
            .storage
            .as_ref()
            .is_some_and(|storage| storage.offers(PRUNE))
        && let Err(cause) = tidy::after(&keeper, &taken.job, &mut following)
    {
        crate::log::warn("cloud", &format!("an empty folder stays: {cause}"));
    }
    if let Ok(mut held) = IN_HAND.lock() {
        *held = None;
    }
    super::activity::announce(app);
    carried
}

/// A storage plugin found on this machine, as Settings - Files offers it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StorageOffer {
    pub executable: String,
    /// The service it keeps files in: `MEGA`.
    pub service: String,
    pub usable: bool,
    pub enabled: bool,
}

/// The storage plugins on this machine. Off the main thread: every plugin
/// found is started to ask what it is.
#[tauri::command(async)]
pub fn cloud_storages(state: State<'_, AppState>) -> Result<Vec<StorageOffer>> {
    let found = crate::plugin::discover(&super::plugins::plugin_directory(&state));
    let conn = state.conn();
    let mut offers = Vec::new();
    for plugin in found {
        let Some(storage) = plugin
            .manifest
            .as_ref()
            .and_then(|manifest| manifest.storage.clone())
        else {
            continue;
        };
        let kept = crate::plugin::settings::kept(&conn, &plugin.executable)?;
        offers.push(StorageOffer {
            executable: plugin.executable,
            service: storage.service,
            usable: plugin.usable,
            enabled: kept.enabled,
        });
    }
    Ok(offers)
}

/// How the files the cloud holds under a work's folder stand.
#[tauri::command(async)]
pub fn work_cloud(state: State<'_, AppState>, work_id: String) -> Result<WorkCloud> {
    let conn = state.conn();
    let work =
        crate::work::get(&conn, &work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(&conn, &work.profile_id)?;
    marks::of_work(&conn, &config, &work, &state.media_dir()?)
}

/// What the cloud holds of the open space outside its works' folders
/// (v0.262). Every work's folder is placed: off the main thread, on a
/// connection of its own.
#[tauri::command(async)]
pub fn cloud_outside_works(state: State<'_, AppState>) -> Result<marks::OutsideWorks> {
    let media = state.media_dir()?;
    let conn = state
        .alongside()
        .open()
        .ok_or_else(|| Error::refused("cloud.unreadable"))?;
    let profile_id = active(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    marks::outside_works(&conn, &config, &profile_id, &media)
}

/// The picture a file is kept by once its place is freed, drawn by the
/// window: the picture itself, or a frame of the video, about 400 px.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
pub struct CloudPreview {
    pub path: String,
    /// A JPEG.
    pub bytes: Vec<u8>,
}

/// Files asked to go up.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
pub struct CloudSend {
    /// Whole paths, under the media folder.
    pub paths: Vec<String>,
    /// Their places freed once they are there.
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    pub previews: Vec<CloudPreview>,
    /// The window's language, which the plugin is told to speak.
    #[serde(default)]
    pub language: Option<String>,
}

/// What asking did.
#[derive(Debug, Clone, Default, Serialize, ts_rs::TS)]
pub struct CloudAsked {
    /// Transfers asked for.
    pub count: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Files that cannot go: not under the media folder, or not on the
    /// disk.
    pub skipped: Vec<String>,
}

/// The space's root and cloud folder, or why files cannot go.
pub(super) fn placed_space(conn: &rusqlite::Connection) -> Result<(String, PathBuf, String)> {
    let profile_id = active(conn)?;
    let config = crate::profile::config_for(conn, &profile_id)?;
    crate::cloud::place::settle(conn, &profile_id, &config)?;
    let (_, folder) = config
        .files()
        .cloud
        .place()
        .ok_or_else(|| Error::refused("cloud.noPlace"))?;
    let root = folder::root(conn, &profile_id)?.ok_or_else(|| Error::refused("folder.noRoot"))?;
    Ok((profile_id, PathBuf::from(root), folder))
}

/// Send files to the space's cloud: kept here, or their places freed once
/// they are there. A file only waits in the queue; the runner carries it.
#[tauri::command(async)]
pub fn cloud_send(
    app: AppHandle,
    state: State<'_, AppState>,
    request: CloudSend,
) -> Result<CloudAsked> {
    let media = state.media_dir()?;
    let conn = state.conn();
    let (profile_id, root, folder) = placed_space(&conn)?;
    let at = crate::time::now();
    let mut asked = CloudAsked::default();
    for path in &request.paths {
        let local = Path::new(path);
        let (Some(placed), Some(stand)) = (
            place_of(&root, &folder, local),
            crate::file_index::stand_of(local),
        ) else {
            asked.skipped.push(path.clone());
            continue;
        };
        if request.free
            && let Some(preview) = request
                .previews
                .iter()
                .find(|preview| folder::same_place(Path::new(&preview.path), local))
        {
            let kept_at = marks::preview_path(&media, &marks::preview_name(&placed.key));
            if let Some(parent) = kept_at.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&kept_at, &preview.bytes)?;
        }
        queue::ask(
            &conn,
            &profile_id,
            &placed.written,
            Direction::Up,
            request.free,
            stand.size,
            request.language.as_deref(),
            &at,
        )?;
        asked.count += 1;
        asked.bytes += stand.size;
    }
    drop(conn);
    nudge();
    told(&app);
    Ok(asked)
}

/// Bring files back from the space's cloud to their places.
#[tauri::command(async)]
pub fn cloud_fetch(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    language: Option<String>,
) -> Result<CloudAsked> {
    let conn = state.conn();
    let (profile_id, root, folder) = placed_space(&conn)?;
    let at = crate::time::now();
    let mut asked = CloudAsked::default();
    for path in &paths {
        let known = place_of(&root, &folder, Path::new(path))
            .map(|placed| record::get(&conn, &profile_id, &placed.key))
            .transpose()?
            .flatten();
        let Some(known) = known else {
            asked.skipped.push(path.clone());
            continue;
        };
        queue::ask(
            &conn,
            &profile_id,
            &known.written,
            Direction::Down,
            false,
            known.size,
            language.as_deref(),
            &at,
        )?;
        asked.count += 1;
        asked.bytes += known.size;
    }
    drop(conn);
    nudge();
    told(&app);
    Ok(asked)
}

/// Send every file under the media folder the cloud does not hold as it
/// stands - the first sending of a space, and every one after (task 3204).
/// A file already up is not asked for again; one waiting already is asked
/// for once.
#[tauri::command(async)]
pub fn cloud_send_everything(
    app: AppHandle,
    state: State<'_, AppState>,
    language: Option<String>,
) -> Result<CloudAsked> {
    let (profile_id, root, folder, hidden) = {
        let conn = state.conn();
        let (profile_id, root, folder) = placed_space(&conn)?;
        let hidden = crate::profile::config_for(&conn, &profile_id)?
            .files()
            .hidden;
        (profile_id, root, folder, hidden)
    };
    // Read off the space: walking a year of files takes a moment.
    let files = files_under(&root, &hidden);
    let conn = state.conn();
    let at = crate::time::now();
    let mut asked = CloudAsked::default();
    for (path, stand) in files {
        let Some(placed) = place_of(&root, &folder, &path) else {
            continue;
        };
        let known = record::get(&conn, &profile_id, &placed.key)?;
        if record::standing(known.as_ref(), Some(stand)) == Some(crate::cloud::Standing::Up) {
            continue;
        }
        queue::ask(
            &conn,
            &profile_id,
            &placed.written,
            Direction::Up,
            false,
            stand.size,
            language.as_deref(),
            &at,
        )?;
        asked.count += 1;
        asked.bytes += stand.size;
    }
    drop(conn);
    nudge();
    told(&app);
    Ok(asked)
}

/// Ask the plugin `plugin` for the folder `folder`, as a place about to be
/// saved: whether it is there (v1.26). A sign-in that is wrong, or a service
/// that does not answer, is said now rather than by the first file sent.
#[tauri::command(async)]
pub fn cloud_check(
    state: State<'_, AppState>,
    plugin: String,
    folder: String,
    language: Option<String>,
) -> Result<bool> {
    let ready = keeper(&state, &plugin, "stat")?;
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: language.as_deref(),
    };
    let there = keeper.stat(
        &folder,
        crate::plugin::Run {
            limit: CHECKING,
            cancel: &AtomicBool::new(false),
            on_progress: &mut |_| {},
        },
    )?;
    Ok(there.is_some())
}

/// How many files only the cloud set now holds (v1.26): said before the space
/// is set to another.
#[tauri::command]
pub fn cloud_only_there(state: State<'_, AppState>) -> Result<usize> {
    let conn = state.conn();
    crate::cloud::place::only_there(&conn, &active(&conn)?)
}

/// Read what the cloud folder holds, and take it: files the disk has at the
/// same size are marked up without sending a byte (task 3202).
#[tauri::command(async)]
pub fn cloud_take_stock(
    app: AppHandle,
    state: State<'_, AppState>,
    language: Option<String>,
) -> Result<Stock> {
    let (profile_id, root, folder, plugin) = {
        let conn = state.conn();
        let (profile_id, root, folder) = placed_space(&conn)?;
        let plugin = crate::profile::config_for(&conn, &profile_id)?
            .files()
            .cloud
            .plugin
            .unwrap_or_default();
        (profile_id, root, folder, plugin)
    };
    let ready = keeper(&state, &plugin, "list")?;
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: language.as_deref(),
    };
    let cancel = AtomicBool::new(false);
    let entries = crate::cloud::Cloud::list(
        &keeper,
        &folder,
        crate::plugin::Run {
            limit: asking(),
            cancel: &cancel,
            on_progress: &mut |_| {},
        },
    )?;
    let tidied = if ready
        .storage
        .as_ref()
        .is_some_and(|storage| storage.offers(PRUNE))
    {
        let mut following = Following {
            cancel: &cancel,
            on_progress: &mut |_| {},
        };
        tidy::left(&keeper, &root, &folder, &entries, &mut following)
    } else {
        0
    };
    let media = state.media_dir()?;
    let conn = state.conn();
    let mut stock = stock::take(
        &conn,
        &profile_id,
        &root,
        &media,
        &folder,
        &entries,
        &crate::time::now(),
    )?;
    stock.tidied = tidied;
    drop(conn);
    told(&app);
    // What is only there now may be drawn by its picture (v0.221).
    super::cloud_pictures::refresh();
    Ok(stock)
}

/// What the open space's files take, on the disk and in the cloud, and what
/// its rules would free now (v0.201, tasks 3205 and 3206). On a connection
/// of its own: every work's folder is read, and the commands go on meanwhile.
#[tauri::command(async)]
pub fn storage_summary(state: State<'_, AppState>) -> Result<FileStorage> {
    let media = state.media_dir()?;
    let conn = state
        .alongside()
        .open()
        .ok_or_else(|| Error::refused("storage.unreadable"))?;
    let profile_id = active(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    storage::read(&conn, &config, &profile_id, &media, &crate::time::now())
}

/// The transfers of the open space, in the order they go, the one in hand
/// with how far along it is.
#[tauri::command]
pub fn cloud_transfers(state: State<'_, AppState>) -> Result<Vec<Transfer>> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let mut transfers = queue::list(&conn, &profile_id)?;
    if let Some(root) = folder::root(&conn, &profile_id)? {
        for transfer in &mut transfers {
            let local = crate::cloud::local_of(Path::new(&root), &transfer.written);
            transfer.path = Some(local.to_string_lossy().into_owned());
        }
    }
    if let Ok(held) = IN_HAND.lock()
        && let Some(held) = held.as_ref()
        && let Some(running) = transfers.iter_mut().find(|one| one.id == held.id)
    {
        running.share = held.share;
    }
    Ok(transfers)
}

/// Ask for a transfer no longer: one under way is stopped.
#[tauri::command]
pub fn cloud_cancel(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    // A move under way is a moment's work, and one cut short would leave the
    // copy where nothing knows it. One waiting, called off, leaves the
    // record where the copy is (v0.257).
    let asked = queue::get(&conn, &id)?.filter(|one| one.direction == Direction::Move);
    if let Some(one) = &asked
        && one.state == queue::TransferState::Running
    {
        return Err(Error::refused("cloud.moving"));
    }
    crate::db::unit::atomically(&conn, |conn| {
        if let Some(one) = &asked
            && let Some(from) = one.moved_from.as_deref()
        {
            crate::cloud::follow::called_off(conn, &profile_id, from, &one.written)?;
        }
        queue::drop(conn, &profile_id, &id)?;
        Ok(())
    })?;
    drop(conn);
    settle(None);
    stop_in_hand(Some(&id));
    told(&app);
    Ok(())
}

/// Try a stalled queue now rather than after its rest (v0.261): the
/// plugin was put beside kilna, or the cloud has room again.
#[tauri::command]
pub fn cloud_try_now(app: AppHandle) {
    stall::lift();
    nudge();
    told(&app);
}

/// Every failed transfer waits again.
#[tauri::command]
pub fn cloud_retry(app: AppHandle, state: State<'_, AppState>) -> Result<usize> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let again = queue::retry(&conn, &profile_id, &crate::time::now())?;
    drop(conn);
    stall::lift();
    nudge();
    told(&app);
    Ok(again)
}

/// What the title bar says of the open space's cloud (v0.261): whether it
/// has one, whether it sends its new files and is held still, and what its
/// queue holds.
#[derive(Debug, Clone, Default, Serialize, ts_rs::TS)]
pub struct CloudStatus {
    /// Whether the space keeps its files in a cloud: the bar says nothing
    /// of one it has not.
    pub placed: bool,
    pub send_new: bool,
    pub paused: bool,
    /// Whether everything under the media folder is in the cloud, as far as
    /// the last look at all of it says: new files go up by themselves, it
    /// left nothing behind, nothing was called off since, and the queue is
    /// empty.
    pub all_there: bool,
    /// Transfers waiting or under way, and what they carry.
    pub waiting: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    pub failed: usize,
    /// Why nothing can be carried, while the queue rests stalled: the
    /// plugin missing or turned off, its account signed out, the cloud
    /// full. Nothing is marked failed for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stalled: Option<crate::error::Reason>,
    /// The file in hand: its name, which way it goes, and how far along.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub running: Option<CloudRunning>,
}

/// The file the runner carries now.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CloudRunning {
    pub name: String,
    pub direction: Direction,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub share: Option<f64>,
}

/// How the open space's cloud and its queue stand, counted.
#[tauri::command]
pub fn cloud_status(state: State<'_, AppState>) -> Result<CloudStatus> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let cloud = crate::profile::config_for(&conn, &profile_id)?
        .files()
        .cloud;
    if cloud.place().is_none() {
        return Ok(CloudStatus::default());
    }
    let counted = queue::counted(&conn, &profile_id)?;
    let paused = queue::paused(&conn, &profile_id)?;
    let stalled = stall::reason(&state.path());
    let in_hand = IN_HAND
        .lock()
        .ok()
        .and_then(|held| held.as_ref().map(|held| (held.id.clone(), held.share)));
    let running = match in_hand {
        Some((id, share)) => queue::get(&conn, &id)?.map(|transfer| CloudRunning {
            name: transfer
                .written
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned(),
            direction: transfer.direction,
            share,
        }),
        None => None,
    };
    Ok(CloudStatus {
        placed: true,
        send_new: cloud.send_new,
        paused,
        all_there: cloud.send_new
            && !paused
            && stalled.is_none()
            && counted.waiting == 0
            && counted.failed == 0
            && settled(&state.path()),
        waiting: counted.waiting,
        bytes: counted.bytes,
        failed: counted.failed,
        stalled,
        running,
    })
}

/// Hold the open space's queue still, or let it go on (v0.261). Held, the
/// file in hand is stopped and waits again from the start - unless it is a
/// move, a moment's work that is let finish.
#[tauri::command]
pub fn cloud_pause(app: AppHandle, state: State<'_, AppState>, paused: bool) -> Result<()> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    queue::pause(&conn, &profile_id, paused, &crate::time::now())?;
    let moving = moving_in_hand(&conn)?;
    drop(conn);
    // Going on is a word to try now, as the stall's own button is.
    if !paused {
        stall::lift();
    }
    if paused && !moving {
        stop_in_hand(None);
    }
    nudge();
    told(&app);
    Ok(())
}

/// Ask for nothing of the queue any more (v0.261): every transfer goes, the
/// file in hand is stopped - but a move under way, a moment's work, is let
/// finish, and one waiting leaves the record where the copy is, as
/// [`cloud_cancel`] does. How many went.
#[tauri::command]
pub fn cloud_cancel_all(app: AppHandle, state: State<'_, AppState>) -> Result<usize> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let gone = crate::db::unit::atomically(&conn, |conn| {
        let mut gone = 0;
        for one in queue::list(conn, &profile_id)? {
            if one.direction == Direction::Move {
                if one.state == queue::TransferState::Running {
                    continue;
                }
                if let Some(from) = one.moved_from.as_deref() {
                    crate::cloud::follow::called_off(conn, &profile_id, from, &one.written)?;
                }
            }
            if queue::drop(conn, &profile_id, &one.id)? {
                gone += 1;
            }
        }
        Ok(gone)
    })?;
    // What was called off is not in the cloud: the bar no longer says so
    // until the next look at the whole folder.
    settle(None);
    let moving = moving_in_hand(&conn)?;
    drop(conn);
    if !moving {
        stop_in_hand(None);
    }
    told(&app);
    Ok(gone)
}

/// Whether the transfer in hand is a move: never stopped half done.
fn moving_in_hand(conn: &rusqlite::Connection) -> Result<bool> {
    let id = IN_HAND
        .lock()
        .ok()
        .and_then(|held| held.as_ref().map(|held| held.id.clone()));
    Ok(match id {
        Some(id) => queue::get(conn, &id)?.is_some_and(|one| one.direction == Direction::Move),
        None => false,
    })
}

/// Stop the transfer in hand - only `id`, when one is named. A move is let
/// finish: its callers ask [`moving_in_hand`] first.
fn stop_in_hand(id: Option<&str>) {
    if let Ok(held) = IN_HAND.lock()
        && let Some(held) = held.as_ref()
        && id.is_none_or(|id| held.id == id)
    {
        held.cancel.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_transfer_keeps_the_refusal_as_the_window_reads_it() {
        let error = Error::refused("cloud.notThere").param("path", "/Channels/a.wav");
        let kept = kept(&error);
        assert_eq!(kept["code"], "cloud.notThere");
        assert_eq!(kept["params"]["path"], "/Channels/a.wav");
    }

    #[test]
    fn the_states_a_transfer_is_in_are_said_in_the_windows_case() {
        assert_eq!(
            serde_json::to_value(crate::cloud::queue::TransferState::Waiting).unwrap(),
            "waiting"
        );
        assert_eq!(serde_json::to_value(Direction::Down).unwrap(), "down");
    }
}
