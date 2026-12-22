//! The space's own copies in its cloud, from the window (v0.222, ADR 0123).
//!
//! A runner of its own sends each copy of the open space's database the
//! cloud is not known to hold, the newest first, squeezed - beside the
//! transfers of the space's files, not behind them: a copy is small and is
//! what a bad day is undone from. With nothing to send it lets the disk go
//! of the copies beyond the newest few the cloud holds whole, and once a day
//! lets the cloud go of the ones it has kept long enough. Each change is
//! said as [`COPIES_EVENT`].
//!
//! A space without a cloud keeps its copies as before: the oldest of each
//! kind go as it opens.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use super::active;
use super::cloud::keeper;
use crate::cloud::carry::Following;
use crate::cloud::copies::{self, Sent};
use crate::error::{Error, Result};
use crate::exchange::backup::{self, BackupKind};
use crate::news::{self, Found, Shelf};
use crate::notices::Source;
use crate::plugin::Progress;
use crate::plugin::storage::Keeper;
use crate::profile::config::CopiesConfig;
use crate::state::AppState;

/// Said when a copy begins to go, moves, goes, fails or leaves the disk or
/// the cloud: Settings - Data reads its list again.
pub const COPIES_EVENT: &str = "cloud:copies";

/// How long the runner rests when nothing is to be sent, before it looks
/// again by itself: a copy is taken when a space opens, which nudges it.
const REST: Duration = Duration::from_secs(5 * 60);

/// How long a copy that failed waits before it is tried again by itself.
const AFTER_FAILURE: Duration = Duration::from_secs(10 * 60);

/// What the runner is doing, for the window to say.
#[derive(Default)]
struct Status {
    /// The space it was last about.
    space: PathBuf,
    /// The copy going up, by name, and how far along.
    sending: Option<(String, Option<f64>)>,
    /// Copies that failed, by name: why, and when.
    failed: BTreeMap<String, (Value, Instant)>,
    /// Why nothing goes: the plugin is not on this machine, say.
    held: Option<Value>,
    /// The day the cloud was last let go of old copies, for this space.
    pruned: Option<String>,
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);

/// Raised to have the runner look now, not at its next round.
static NUDGE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Read and change the status, for the space `space`: another space's
/// status is no status of this one.
fn status<T>(space: &Path, change: impl FnOnce(&mut Status) -> T) -> T {
    let mut held = STATUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let status = held.get_or_insert_with(Status::default);
    if status.space != space {
        *status = Status {
            space: space.to_path_buf(),
            ..Status::default()
        };
    }
    change(status)
}

/// Have the runner look for a copy to send now.
pub fn nudge() {
    let (asked, wake) = &NUDGE;
    if let Ok(mut asked) = asked.lock() {
        *asked = true;
        wake.notify_one();
    }
}

fn rest() {
    let (asked, wake) = &NUDGE;
    let Ok(guard) = asked.lock() else {
        std::thread::sleep(REST);
        return;
    };
    let mut guard = wake
        .wait_timeout_while(guard, REST, |asked| !*asked)
        .map_or_else(|poisoned| poisoned.into_inner().0, |(guard, _)| guard);
    *guard = false;
}

fn told(app: &AppHandle) {
    let _ = app.emit(COPIES_EVENT, ());
}

/// Tell the bell which copies failed and were not sent since (v1.12): a copy
/// nobody knows is missing is found missing on the bad day.
fn ring(app: &AppHandle, state: &AppState, space: &Path) {
    let id = state.space_id();
    let failed: Vec<Found> = status(space, |status| {
        status
            .failed
            .keys()
            .map(|name| Found::new(name.clone(), None))
            .collect()
    });
    let shelf = Shelf {
        source: Source::Copies,
        space: &id,
        kind: "failed",
    };
    match news::set(&state.app(), shelf, &failed) {
        Ok(true) => super::notices::changed(app),
        Ok(false) => {}
        Err(cause) => crate::log::warn("backup", &format!("the bell was not told: {cause}")),
    }
}

/// A refusal as the window reads one.
fn kept(error: &Error) -> Value {
    serde_json::to_value(error).unwrap_or_else(|_| serde_json::json!(error.to_string()))
}

/// Start the runner. Called once, at setup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            match step(&app) {
                Ok(true) => {}
                Ok(false) => rest(),
                Err(cause) => {
                    crate::log::warn("backup", &format!("the copies' runner stopped: {cause}"));
                    rest();
                }
            }
        }
    });
}

/// The open space's cloud, as its copies need it: the plugin, the folder,
/// and how the copies are kept. `None` for a space without one.
fn place(state: &AppState) -> Result<Option<(String, String, CopiesConfig)>> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    let cloud = config.files().cloud;
    Ok(cloud
        .place()
        .map(|(plugin, folder)| (plugin.to_owned(), folder, cloud.copies)))
}

/// Send the next copy, or tidy the disk and the cloud. Whether a copy was
/// sent: the runner looks for the next at once, and rests otherwise.
fn step(app: &AppHandle) -> Result<bool> {
    let state = app.state::<AppState>();
    // A space held by another machine is that machine's to look after.
    if state.held_by().is_some() {
        return Ok(false);
    }
    let space = state.folder().path().to_path_buf();
    let Some((plugin, folder, kept_as)) = place(&state)? else {
        status(&space, |status| status.held = None);
        return Ok(false);
    };
    let ready = match keeper(&state, &plugin, "put") {
        Ok(ready) => ready,
        Err(error) => {
            let changed = status(&space, |status| {
                let said = Some(kept(&error));
                let changed = status.held != said;
                status.held = said;
                changed
            });
            if changed {
                told(app);
            }
            return Ok(false);
        }
    };
    status(&space, |status| status.held = None);
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: None,
    };
    let cancel = AtomicBool::new(false);

    let next = copies::unsent(&space)?.into_iter().find(|copy| {
        status(&space, |status| {
            status
                .failed
                .get(&copy.name)
                .is_none_or(|(_, when)| when.elapsed() >= AFTER_FAILURE)
        })
    });
    if let Some(copy) = next {
        status(&space, |status| {
            status.sending = Some((copy.name.clone(), None))
        });
        told(app);
        let mut said = Instant::now();
        let mut on_progress = |progress: Progress| {
            let Some(share) = progress.progress else {
                return;
            };
            status(&space, |status| {
                if let Some((_, at)) = status.sending.as_mut() {
                    *at = Some(share);
                }
            });
            if said.elapsed() >= Duration::from_secs(1) {
                said = Instant::now();
                told(app);
            }
        };
        let sent = copies::send(
            &keeper,
            &space,
            &folder,
            &copy,
            &mut Following {
                cancel: &cancel,
                on_progress: &mut on_progress,
            },
            &crate::time::now(),
        );
        let ok = status(&space, |status| {
            status.sending = None;
            match &sent {
                Ok(_) => {
                    status.failed.remove(&copy.name);
                    true
                }
                Err(error) => {
                    status
                        .failed
                        .insert(copy.name.clone(), (kept(error), Instant::now()));
                    false
                }
            }
        });
        match &sent {
            Ok(sent) => crate::log::info(
                "backup",
                &format!("sent {} to the cloud as {}", copy.name, sent.remote),
            ),
            Err(error) => crate::log::warn(
                "backup",
                &format!("could not send {} to the cloud: {error}", copy.name),
            ),
        }
        told(app);
        // The space may have been left while the copy went up.
        if state.folder().path() == space {
            ring(app, &state, &space);
        }
        return Ok(ok);
    }

    // Nothing to send: the disk lets go of what the cloud holds whole, and
    // once a day the cloud of what it kept long enough.
    let mut nothing = |_: Progress| {};
    let mut following = Following {
        cancel: &cancel,
        on_progress: &mut nothing,
    };
    let gone = copies::trim(&keeper, &space, kept_as.kept_on_disk(), &mut following)?;
    if !gone.is_empty() {
        crate::log::info(
            "backup",
            &format!(
                "the cloud holds them: let {} go from the disk",
                gone.join(", ")
            ),
        );
        told(app);
    }
    let now = crate::time::now();
    let today = now.get(..10).unwrap_or_default().to_owned();
    if status(&space, |status| {
        status.pruned.as_deref() != Some(today.as_str())
    }) {
        let gone = copies::prune(&keeper, &space, &folder, kept_as.days, &now, &mut following)?;
        status(&space, |status| status.pruned = Some(today));
        if !gone.is_empty() {
            crate::log::info(
                "backup",
                &format!(
                    "kept long enough: let {} go from the cloud",
                    gone.join(", ")
                ),
            );
            told(app);
        }
    }
    Ok(false)
}

/// Where a copy stands with the cloud, as Settings - Data says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum CopyGoing {
    /// Waits to go up.
    Waiting,
    /// Going up now.
    Sending,
    /// Failed, and is tried again in a while.
    Failed,
}

/// One copy of the space, on the disk, in the cloud, or both.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SpaceCopy {
    pub name: String,
    pub kind: BackupKind,
    pub made_at: String,
    /// What it takes on the disk; what it takes in the cloud when it is
    /// only there.
    #[ts(type = "number")]
    pub bytes: u64,
    /// Its database on the disk, to put back.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    pub in_cloud: bool,
    /// How it goes up, while it is not there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub going: Option<CopyGoing>,
    /// How far along, from 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub share: Option<f64>,
    /// Why it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub error: Option<Value>,
}

/// The space's copies, and whether it has a cloud to send them to.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SpaceCopies {
    pub cloud: bool,
    /// Why nothing goes up: the plugin is not on this machine, say.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub held: Option<Value>,
    pub copies: Vec<SpaceCopy>,
}

/// The copies as they stand: the disk's and what was seen of the cloud's.
fn copies_now(state: &AppState) -> Result<SpaceCopies> {
    let space = state.folder().path().to_path_buf();
    let cloud = place(state)?.is_some();
    let known = copies::sent(&space);
    let (sending, failed, held) = status(&space, |status| {
        (
            status.sending.clone(),
            status
                .failed
                .iter()
                .map(|(name, (error, _))| (name.clone(), error.clone()))
                .collect::<BTreeMap<_, _>>(),
            status.held.clone(),
        )
    });
    let mut listed = Vec::new();
    let on_disk = backup::kept(&space)?;
    for copy in &on_disk {
        let in_cloud = known
            .iter()
            .any(|one| one.name == copy.name && one.bytes == copy.bytes);
        let going_now = sending.as_ref().filter(|(name, _)| *name == copy.name);
        let error = failed.get(&copy.name).cloned();
        let going = (cloud && !in_cloud).then(|| {
            if going_now.is_some() {
                CopyGoing::Sending
            } else if error.is_some() {
                CopyGoing::Failed
            } else {
                CopyGoing::Waiting
            }
        });
        listed.push(SpaceCopy {
            name: copy.name.clone(),
            kind: copy.kind,
            made_at: copy.made_at.clone(),
            bytes: copy.bytes,
            path: Some(copy.path.clone()),
            in_cloud,
            share: going_now.and_then(|(_, share)| *share),
            error: going.filter(|one| *one == CopyGoing::Failed).and(error),
            going,
        });
    }
    if cloud {
        for there in known
            .iter()
            .filter(|one| !on_disk.iter().any(|copy| copy.name == one.name))
        {
            listed.push(only_there(there));
        }
    }
    listed.sort_by(|a, b| (&b.made_at, &b.name).cmp(&(&a.made_at, &a.name)));
    Ok(SpaceCopies {
        cloud,
        held: if cloud { held } else { None },
        copies: listed,
    })
}

fn only_there(sent: &Sent) -> SpaceCopy {
    SpaceCopy {
        name: sent.name.clone(),
        kind: sent.kind,
        made_at: sent.made_at.clone(),
        bytes: sent.remote_bytes,
        path: None,
        in_cloud: true,
        going: None,
        share: None,
        error: None,
    }
}

/// The open space's copies: on the disk, in its cloud as last seen, and how
/// the ones not there yet are going.
#[tauri::command]
pub fn space_copies(state: State<'_, AppState>) -> Result<SpaceCopies> {
    copies_now(&state)
}

/// The open space's copies, with its cloud's folder of copies read again:
/// a copy sent from another machine, or before the space was put back, is
/// known again, and one the cloud no longer has is forgotten. Off the main
/// thread: the cloud is asked.
#[tauri::command(async)]
pub fn space_copies_listed(state: State<'_, AppState>) -> Result<SpaceCopies> {
    if let Some((plugin, folder, _)) = place(&state)? {
        let ready = keeper(&state, &plugin, "list")?;
        let keeper = Keeper {
            path: &ready.path,
            settings: &ready.settings,
            language: None,
        };
        let cancel = AtomicBool::new(false);
        let mut nothing = |_: Progress| {};
        let space = state.folder().path().to_path_buf();
        let asked_at = crate::time::now();
        let listed = copies::listed(
            &keeper,
            &space,
            &folder,
            &mut Following {
                cancel: &cancel,
                on_progress: &mut nothing,
            },
        )?;
        copies::reconcile(&space, &listed, &asked_at)?;
    }
    copies_now(&state)
}

/// Bring a copy only the cloud holds back to the disk, and put it back over
/// the space, as a copy on the disk is put back. Refused while anything is
/// going, as a restore is.
#[tauri::command(async)]
pub fn restore_cloud_copy(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    language: Option<String>,
) -> Result<super::upkeep::Restored> {
    super::spaces::nothing_going(&state)?;
    let space = state.folder().path().to_path_buf();
    let Some((plugin, _, _)) = place(&state)? else {
        return Err(Error::refused("cloud.noPlace"));
    };
    let known = copies::sent(&space);
    let Some(there) = known.iter().find(|one| one.name == name) else {
        return Err(Error::refused("backup.notFound").param("path", name));
    };
    let ready = keeper(&state, &plugin, "get")?;
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: language.as_deref(),
    };
    let cancel = AtomicBool::new(false);
    let mut nothing = |_: Progress| {};
    let brought = copies::fetch(
        &keeper,
        &space,
        there,
        &mut Following {
            cancel: &cancel,
            on_progress: &mut nothing,
        },
    )?;
    crate::log::info(
        "backup",
        &format!(
            "brought {name} back from the cloud to {}",
            brought.display()
        ),
    );
    let restored = super::upkeep::restore_from(&state, &brought);
    told(&app);
    nudge();
    restored
}

/// Try the copies that failed again, now.
#[tauri::command]
pub fn space_copies_retry(state: State<'_, AppState>) {
    let space = state.folder().path().to_path_buf();
    status(&space, |status| status.failed.clear());
    nudge();
}
