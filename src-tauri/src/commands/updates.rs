//! Looking for what is new outside the space (v1.12, ADR 0169): packs in the
//! registries, releases of kilna and of the plugins. A while after the start
//! and once a day; what is found goes to the bell ([`crate::news`]).
//!
//! It asks sites, so a source the person silenced is not looked for at all.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::packs::{AppCache, builtin};
use crate::error::Result;
use crate::news::{self, Found, MACHINE, Shelf};
use crate::notices::{self, Source};
use crate::packs::{self, Read, Registry};
use crate::plugin;
use crate::profile::config::Label;
use crate::releases::{self, Channel, Following};
use crate::state::AppState;

/// How long after the start the first look is: the window opens first.
const FIRST: Duration = Duration::from_secs(20);
/// How long between looks.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How often it is asked whether it is time: a sleeping machine stretches a
/// long rest, and the day is counted by its clock.
const TICK: Duration = Duration::from_secs(10 * 60);

/// The releases of kilna itself found.
const APP: Shelf<'_> = Shelf {
    source: Source::Updates,
    space: MACHINE,
    kind: "app",
};
/// The releases of plugins found.
const PLUGINS: Shelf<'_> = Shelf {
    source: Source::Updates,
    space: MACHINE,
    kind: "plugin",
};
/// The packs that were in no registry before.
const NEW_PACKS: Shelf<'_> = Shelf {
    source: Source::Packs,
    space: MACHINE,
    kind: "new",
};

/// Raised to have it look now.
static NUDGE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// The packs as they were last read, for the spaces to be held against.
static PACKS: Mutex<Option<Arc<Read>>> = Mutex::new(None);

/// The packs as they were last read; none before the first look.
pub(super) fn packs_read() -> Option<Arc<Read>> {
    PACKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(Arc::clone)
}

/// Look now, not tomorrow: a registry was added, a source is heard again.
pub(super) fn look_again() {
    let (asked, wake) = &NUDGE;
    *asked.lock().unwrap_or_else(PoisonError::into_inner) = true;
    wake.notify_one();
}

/// Rest for `time`, or until asked. Whether it was asked.
fn rest(time: Duration) -> bool {
    let (asked, wake) = &NUDGE;
    let guard = asked.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut guard, _) = wake
        .wait_timeout_while(guard, time, |asked| !*asked)
        .unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut *guard)
}

/// Start looking. Called once, at setup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // The kilna that was new before this one was installed is not new.
        if let Err(cause) = settle(&app) {
            crate::log::warn("updates", &format!("what is settled was kept: {cause}"));
        }
        rest(FIRST);
        loop {
            let began = SystemTime::now();
            if let Err(cause) = look(&app) {
                crate::log::warn("updates", &format!("the look was cut short: {cause}"));
            }
            loop {
                let asked = rest(TICK);
                // A clock set back is no reason to wait longer than a day.
                if asked || began.elapsed().map_or(true, |gone| gone >= EVERY) {
                    break;
                }
            }
        }
    });
}

/// What a found release is kept under: the thing and its version, so a later
/// version is news again.
fn thing(name: &str, version: &str) -> String {
    format!("{name}@{version}")
}

/// Let go of the kilnas found that are not news here: this one or an older,
/// and one the channel does not give. Whether any went.
fn settle(app: &AppHandle) -> Result<bool> {
    let state = app.state::<AppState>();
    let current = app.package_info().version.to_string();
    let channel = releases::following(state.app_dir()).channel;
    let conn = state.app();
    let standing: Vec<Found> = news::on(&conn, APP)?
        .into_iter()
        .filter(|one| {
            one.thing.rsplit_once('@').is_some_and(|(_, version)| {
                releases::is_newer(version, &current) && channel.gives(version)
            })
        })
        .collect();
    news::set(&conn, APP, &standing)
}

fn look(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let quiet = notices::quieted(&state.app())?;
    let mut changed = false;
    if !quiet.contains(&Source::Packs) {
        changed |= look_at_packs(app, &state)?;
    }
    if !quiet.contains(&Source::Updates) {
        changed |= look_at_releases(app, &state)?;
    }
    if changed {
        super::notices::changed(app);
    }
    Ok(())
}

fn look_at_packs(app: &AppHandle, state: &AppState) -> Result<bool> {
    let sources = packs::sources(&state.app())?;
    let builtin: PathBuf = builtin(app);
    let cache = AppCache(state);
    let registry = Registry::new(&builtin, &cache);
    let read = packs::read_all(&registry, &sources);

    let mut changed = false;
    {
        let conn = state.app();
        for source in &sources {
            let id = source.id();
            let offered: Vec<&packs::PackEntry> = read
                .packs
                .iter()
                .filter(|(from, ..)| from.id() == id)
                .map(|(_, entry, _)| entry)
                .collect();
            let ids: Vec<&str> = offered.iter().map(|entry| entry.id.as_str()).collect();
            for new in news::met(&conn, &id, &ids)? {
                if let Some(entry) = offered.iter().find(|entry| entry.id == new) {
                    let found = Found::new(new, Some(entry.title.clone()));
                    changed |= news::add(&conn, NEW_PACKS, &found)?;
                }
            }
        }
    }
    *PACKS.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(read));
    super::notices::look_at_every_space();
    Ok(changed)
}

fn look_at_releases(app: &AppHandle, state: &AppState) -> Result<bool> {
    let mut changed = false;
    let kilna = releases::check(state.app_dir(), &app.package_info().version.to_string());
    // Nothing answered: what was found before stands.
    if let Some(latest) = &kilna.latest {
        let found = kilna.newer.then(|| Found {
            thing: thing("kilna", latest),
            name: Some(Label::One(format!("kilna {latest}"))),
            url: kilna.url.clone(),
        });
        changed |= news::set(&state.app(), APP, found.as_slice())?;
    }

    let before = news::on(&state.app(), PLUGINS)?;
    let mut found = Vec::new();
    for plugin in plugin::discover(&super::plugins::plugin_directory(state)) {
        let Some(manifest) = &plugin.manifest else {
            continue;
        };
        let Some(releases) = manifest
            .repository
            .as_deref()
            .and_then(releases::releases_of)
        else {
            continue;
        };
        let check = releases::check_at(&releases, &manifest.version);
        match &check.latest {
            Some(latest) if check.newer => found.push(Found {
                thing: thing(&plugin.executable, latest),
                name: Some(Label::One(format!("{} {latest}", manifest.name))),
                url: check.url.clone(),
            }),
            Some(_) => {}
            None => found.extend(
                before
                    .iter()
                    .filter(|one| {
                        one.thing.rsplit_once('@').is_some_and(|(name, version)| {
                            name == plugin.executable
                                && releases::is_newer(version, &manifest.version)
                        })
                    })
                    .cloned(),
            ),
        }
    }
    changed |= news::set(&state.app(), PLUGINS, &found)?;
    Ok(changed)
}

/// A release newer than what is installed.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Update {
    /// `kilna`, or a plugin by its executable.
    pub name: String,
    pub version: String,
    /// The release's page.
    pub url: Option<String>,
}

/// The newer releases found at the last look: kilna's own and the plugins'.
#[tauri::command]
pub fn list_updates(state: State<'_, AppState>) -> Result<Vec<Update>> {
    let conn = state.app();
    let mut found = news::on(&conn, APP)?;
    found.extend(news::on(&conn, PLUGINS)?);
    Ok(found
        .into_iter()
        .filter_map(|one| {
            let (name, version) = one.thing.rsplit_once('@')?;
            Some(Update {
                name: name.to_owned(),
                version: version.to_owned(),
                url: one.url.clone(),
            })
        })
        .collect())
}

/// Which of kilna's lines this machine is on, and where each leads (v1.38,
/// ADR 0192).
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct UpdateChannel {
    pub channel: Channel,
    /// Whether this kilna is an early build itself: on the stable channel it
    /// stays until the major it is of is out.
    pub early: bool,
    /// The major version the alphas are of.
    pub next: u32,
    /// The newest stable release seen; none before the first look.
    pub stable: Option<String>,
}

fn channel_of(app: &AppHandle, kept: Following) -> UpdateChannel {
    let current = app.package_info().version.to_string();
    UpdateChannel {
        channel: kept.channel,
        early: releases::is_early(&current),
        next: u32::try_from(releases::next_major(&current)).unwrap_or(u32::MAX),
        stable: kept.stable,
    }
}

#[tauri::command]
pub fn update_channel(app: AppHandle, state: State<'_, AppState>) -> UpdateChannel {
    channel_of(&app, releases::following(state.app_dir()))
}

/// Follow another line. Nothing is installed by it: what the other channel had
/// found is let go, and the new one is asked in the background.
#[tauri::command]
pub fn set_update_channel(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: Channel,
) -> Result<UpdateChannel> {
    let kept = releases::follow(state.app_dir(), |kept| kept.channel = channel)?;
    crate::log::info("updates", &format!("following {channel:?}"));
    if settle(&app)? {
        super::notices::changed(&app);
    }
    look_again();
    Ok(channel_of(&app, kept))
}
