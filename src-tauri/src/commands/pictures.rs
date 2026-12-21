//! Pictures kept as WebP (v0.260, ADR 0155): the switch, what turning it on
//! would free, the sweep that writes them while the window is open, and the
//! originals it holds in kilna's trash.
//!
//! The sweep reads the space a work at a time and writes a picture with the
//! space held only for the moment it is put in its place: making a WebP of a
//! large picture takes seconds, and the window is not kept waiting for it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::active;
use crate::as_webp::held::{self, HeldOriginal};
use crate::as_webp::sweep::{self, Candidate, PictureEstimate, Place, Settled, Tally};
use crate::error::{Error, Result};
use crate::state::AppState;

/// Said when the sweep moves on, and when an original is held, brought back
/// or let go.
pub const PICTURES_EVENT: &str = "pictures:changed";

/// How long the sweep rests between rounds while nothing asks it: a picture
/// waits for its work to have been out a fortnight, so a few hours late is
/// on time.
const REST: Duration = Duration::from_secs(6 * 60 * 60);

/// How long after kilna opens the sweep first looks: the window is busy
/// drawing itself then.
const FIRST_LOOK: Duration = Duration::from_secs(120);

/// How many pictures are made at once, at most: half the machine's
/// threads, so the window and whatever else a person runs keep the rest.
const AT_ONCE: usize = 3;

/// How many pictures are read to say what turning it on would free.
const SAMPLED: usize = 9;

/// Where the sweep is, as Settings - Files shows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "PictureSweep")]
pub struct Sweep {
    pub running: bool,
    /// Pictures settled this round, of how many.
    pub done: usize,
    pub total: usize,
    /// What the pictures written this round free, once their originals go.
    #[ts(type = "number")]
    pub freed: u64,
    /// Kept as they are this round.
    pub kept: usize,
    /// Not written for a refusal; said in the log.
    pub failed: usize,
}

/// The switch and the sweep, for Settings - Files.
#[derive(Debug, Clone, Copy, Serialize, ts_rs::TS)]
#[ts(rename = "PicturesState")]
pub struct PicturesState {
    pub on: bool,
    pub sweep: Sweep,
    /// The originals waiting in the trash.
    pub held: Tally,
}

static SWEEP: Mutex<Sweep> = Mutex::new(Sweep {
    running: false,
    done: 0,
    total: 0,
    freed: 0,
    kept: 0,
    failed: 0,
});

/// Raised to stop a round: the switch turned off, another space opened.
static STOP: AtomicBool = AtomicBool::new(false);

/// Asked to look now, and the sweep waiting to be asked.
static ASKED: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

fn told(app: &AppHandle) {
    let _ = app.emit(PICTURES_EVENT, ());
}

fn swept() -> Sweep {
    SWEEP
        .lock()
        .map_or_else(|poisoned| *poisoned.into_inner(), |held| *held)
}

fn sweeping(change: impl FnOnce(&mut Sweep)) {
    let mut held = SWEEP
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    change(&mut held);
}

/// Have the sweep look now, not at its next round.
pub fn nudge() {
    let (asked, woken) = &ASKED;
    if let Ok(mut asked) = asked.lock() {
        *asked = true;
        woken.notify_all();
    }
}

fn rest(longest: Duration) {
    let (asked, woken) = &ASKED;
    let Ok(guard) = asked.lock() else {
        std::thread::sleep(longest);
        return;
    };
    let mut guard = woken
        .wait_timeout_while(guard, longest, |asked| !*asked)
        .map_or_else(|poisoned| poisoned.into_inner().0, |(guard, _)| guard);
    *guard = false;
}

/// Start the sweep. Called once, at setup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("pictures".into())
        .spawn(move || {
            rest(FIRST_LOOK);
            loop {
                STOP.store(false, Ordering::SeqCst);
                if let Err(cause) = round(&app) {
                    crate::log::warn("pictures", &format!("the sweep stopped: {cause}"));
                }
                sweeping(|sweep| sweep.running = false);
                told(&app);
                rest(REST);
            }
        });
}

/// Whether the open space still wants its pictures written, and is still
/// the one the round began in.
fn wanted(state: &AppState, space: &std::path::Path) -> bool {
    if STOP.load(Ordering::SeqCst) || state.path() != space || state.held_by().is_some() {
        return false;
    }
    let conn = state.conn();
    active(&conn)
        .and_then(|profile_id| crate::profile::config_for(&conn, &profile_id))
        .is_ok_and(|config| config.files().pictures.webp)
}

/// The pictures of the open space that may be written now, and those that
/// wait for their works, read a work at a time.
fn survey(state: &AppState, space: &std::path::Path) -> Result<(Vec<Candidate>, Vec<Candidate>)> {
    let (config, works, kept) = {
        let conn = state.conn();
        let profile_id = active(&conn)?;
        let config = crate::profile::config_for(&conn, &profile_id)?;
        held::finish_holding(&conn, &profile_id)?;
        let works = crate::work::list(&conn, &profile_id, &crate::work::WorkFilter::default())?;
        (config, works, held::kept(&conn, &profile_id)?)
    };
    // Read by its first ten letters: the day.
    let today = crate::time::now();
    let mut ready = Vec::new();
    let mut waiting = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for work in works {
        if state.path() != space {
            return Err(Error::refused("pictures.spaceChanged"));
        }
        let conn = state.conn();
        let found = sweep::of_work(&conn, &config, &work, &today, &kept)?;
        drop(conn);
        // A folder two works share lists its pictures under both.
        for one in found.ready {
            if seen.insert(one.path.clone()) {
                ready.push(one);
            }
        }
        for one in found.waiting {
            if seen.insert(one.path.clone()) {
                waiting.push(one);
            }
        }
    }
    Ok((ready, waiting))
}

/// How many pictures are made at once on this machine.
fn at_once() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |threads| threads.get() / 2)
        .clamp(1, AT_ONCE)
}

/// One round: every picture that may be written now, written.
fn round(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let space = state.path();
    if !wanted(&state, &space) {
        return Ok(());
    }
    let (ready, _) = survey(&state, &space)?;
    sweeping(|sweep| {
        *sweep = Sweep {
            running: true,
            total: ready.len(),
            ..Sweep::default()
        };
    });
    told(app);
    let next = Mutex::new(0_usize);
    let said = Mutex::new(Instant::now());
    std::thread::scope(|scope| {
        for _ in 0..at_once() {
            scope.spawn(|| {
                loop {
                    let at = {
                        let Ok(mut next) = next.lock() else { return };
                        let at = *next;
                        *next += 1;
                        at
                    };
                    let Some(candidate) = ready.get(at) else {
                        return;
                    };
                    if !wanted(&state, &space) {
                        return;
                    }
                    let settled = write_one(&state, &space, candidate);
                    sweeping(|sweep| {
                        sweep.done += 1;
                        match &settled {
                            Ok(Settled::Written { freed, .. }) => sweep.freed += freed,
                            Ok(Settled::Kept(_)) => sweep.kept += 1,
                            Ok(Settled::Later) => {}
                            Err(_) => sweep.failed += 1,
                        }
                    });
                    if let Err(cause) = settled {
                        crate::log::warn(
                            "pictures",
                            &format!("{} not written: {cause}", candidate.path.display()),
                        );
                    }
                    // Twice a second at most: a progress line, not a flood.
                    if let Ok(mut said) = said.lock()
                        && said.elapsed() >= Duration::from_millis(500)
                    {
                        *said = Instant::now();
                        told(app);
                    }
                }
            });
        }
    });
    Ok(())
}

/// Make one picture's WebP, the space let go, and put it in its place.
fn write_one(state: &AppState, space: &std::path::Path, candidate: &Candidate) -> Result<Settled> {
    let prepared = sweep::prepare(candidate)?;
    let conn = state.conn();
    if state.path() != space {
        return Ok(Settled::Later);
    }
    let profile_id = active(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    let root = crate::folder::root(&conn, &profile_id)?.map(std::path::PathBuf::from);
    let holding = held::folder_of(&conn)?;
    let at = crate::time::now();
    let settled = sweep::settle(
        &conn,
        &Place {
            profile_id: &profile_id,
            root: root.as_deref(),
            cloud: config.files().cloud.place().is_some(),
            holding: &holding,
            at: &at,
        },
        candidate,
        prepared,
    )?;
    if matches!(settled, Settled::Written { .. }) {
        super::cloud::wake();
    }
    Ok(settled)
}

/// The switch, the sweep, and the originals waiting in the trash.
#[tauri::command]
pub fn pictures_state(state: State<'_, AppState>) -> Result<PicturesState> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    let (pictures, bytes) = held::tally(&conn, &profile_id)?;
    Ok(PicturesState {
        on: config.files().pictures.webp,
        sweep: swept(),
        held: Tally { pictures, bytes },
    })
}

/// What turning the switch on would write and free: every picture that
/// would be written counted, a few of them written to read what the rest
/// would come to. Seconds, with the space held only to read it.
#[tauri::command(async)]
pub fn pictures_estimate(state: State<'_, AppState>) -> Result<PictureEstimate> {
    {
        let space = state.path();
        let (ready, waiting) = survey(&state, &space)?;
        let picked = sweep::sample(&ready, SAMPLED);
        let next = Mutex::new(0_usize);
        let out = Mutex::new(vec![None; picked.len()]);
        std::thread::scope(|scope| {
            for _ in 0..at_once() {
                scope.spawn(|| {
                    loop {
                        let at = {
                            let Ok(mut next) = next.lock() else { return };
                            let at = *next;
                            *next += 1;
                            at
                        };
                        let Some(candidate) = picked.get(at) else {
                            return;
                        };
                        if let Ok(sweep::Prepared::Made(made)) = sweep::prepare(candidate)
                            && let Ok(mut out) = out.lock()
                        {
                            out[at] = Some(made.bytes.len() as u64);
                        }
                    }
                });
            }
        });
        let written: Vec<Option<u64>> = out
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let sampled: Vec<(&Candidate, Option<u64>)> = picked.into_iter().zip(written).collect();
        Ok(sweep::estimate(&ready, &waiting, &sampled))
    }
}

/// Turn the switch on or off. On, the sweep looks at once; off, a round
/// under way stops after the pictures in hand. Pictures written stay WebP,
/// and their originals stay in the trash.
#[tauri::command]
pub fn pictures_set_webp(
    app: AppHandle,
    state: State<'_, AppState>,
    on: bool,
) -> Result<crate::profile::Profile> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let mut config = crate::profile::config_for(&conn, &profile_id)?;
    let mut files = config.files();
    files.pictures.webp = on;
    config.files = Some(files);
    let profile = crate::actions::profile::update_config(&conn, &profile_id, &config)?;
    drop(conn);
    if on {
        STOP.store(false, Ordering::SeqCst);
        nudge();
    } else {
        STOP.store(true, Ordering::SeqCst);
    }
    told(&app);
    Ok(profile)
}

/// The originals the open space holds in the trash, newest first.
#[tauri::command]
pub fn held_originals(state: State<'_, AppState>) -> Result<Vec<HeldOriginal>> {
    let conn = state.conn();
    held::list(&conn, &active(&conn)?)
}

/// Bring a held original back to its place, from the trash. Its own
/// command, beside the trash's: the holding is this machine's record of a
/// file, never a gesture of the space's log (ADR 0155).
#[tauri::command]
pub fn restore_original(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let conn = state.conn();
    held::restore(&conn, &active(&conn)?, &id, &crate::time::now())?;
    drop(conn);
    super::cloud::wake();
    told(&app);
    Ok(())
}

/// Bring several held originals back: how many came, and why the rest did
/// not.
#[tauri::command]
pub fn restore_originals(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<crate::actions::BulkOutcome> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let at = crate::time::now();
    let mut outcome = crate::actions::BulkOutcome {
        changed: 0,
        skipped: Vec::new(),
    };
    for id in ids {
        match held::restore(&conn, &profile_id, &id, &at) {
            Ok(()) => outcome.changed += 1,
            Err(cause) => outcome.skipped.push(crate::actions::Skipped {
                id,
                title: None,
                reason: cause.reason(),
            }),
        }
    }
    drop(conn);
    super::cloud::wake();
    told(&app);
    Ok(outcome)
}

/// Let held originals go for good: their files leave the disk. How many
/// went.
#[tauri::command]
pub fn purge_originals(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<usize> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    for id in &ids {
        held::purge(&conn, &profile_id, id)?;
    }
    drop(conn);
    told(&app);
    Ok(ids.len())
}

/// Let every held original go, as emptying the trash does. How many went.
#[tauri::command]
pub fn empty_originals(app: AppHandle, state: State<'_, AppState>) -> Result<usize> {
    let conn = state.conn();
    let gone = held::empty(&conn, &active(&conn)?)?;
    drop(conn);
    if gone > 0 {
        told(&app);
    }
    Ok(gone)
}
