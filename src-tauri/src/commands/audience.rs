//! The audience listened to by itself (v1.14, ADR 0171): the comments read
//! through every publishing plugin of every space in turn, and the pinned
//! comments of what has just gone out put up, where the person asked for it.

use std::collections::BTreeSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager, State};

use super::background::say;
use super::numbers::is_counted;
use super::pins::{Ask, PinChoice, pins_run, went_out_since};
use super::publish::through;
use super::{comments, desk};
use crate::audience::{self, Turns};
use crate::background::{self, BackgroundSettings, Chore, HeardComment, News, Told, WentOut};
use crate::comment;
use crate::error::Result;
use crate::plugin::settings::quotas;
use crate::state::AppState;

/// How long after the start the first round is, and how often it is asked
/// whether a turn has come.
const FIRST: Duration = Duration::from_secs(120);
const TICK: Duration = Duration::from_secs(60);

/// How far back a release may have gone out for its pinned comment to be put
/// up by itself: one a machine was off for is caught up with, last month's
/// silence is somebody's choice.
const PINNED_WITHIN_DAYS: i64 = 7;

/// Start listening. Called once, at setup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST);
        let mut turns = Turns::read(app.state::<AppState>().app_dir());
        loop {
            round(&app, &mut turns);
            std::thread::sleep(TICK);
        }
    });
}

/// The time it is where the person is, `HH:MM`.
fn clock(state: &AppState) -> String {
    state
        .app()
        .query_row("SELECT strftime('%H:%M', 'now', 'localtime')", [], |row| {
            row.get(0)
        })
        .unwrap_or_default()
}

fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// One round of the spaces, the open one first: every plugin whose turn has
/// come is asked, one after another.
fn round(app: &AppHandle, turns: &mut Turns) {
    let state = app.state::<AppState>();
    let mut spaces = vec![(state.space_id(), String::new())];
    spaces.extend(
        background::others(&state)
            .into_iter()
            .map(|space| (space.id, space.name)),
    );
    for (id, name) in spaces {
        for plugin in publishers(&state, &id).unwrap_or_default() {
            // Read at each turn: a turn takes minutes, and what is switched
            // off meanwhile is off.
            let settings = background::settings(state.app_dir());
            if settings
                .quiet
                .as_ref()
                .is_some_and(|quiet| quiet.hold(&clock(&state)))
            {
                return;
            }
            let pins = settings.pins_since(&id, &plugin).map(str::to_owned);
            let every = match settings.comments {
                0 if pins.is_none() => continue,
                0 => audience::EVERY,
                every => every,
            };
            if !turns.is_due(&id, &plugin, every, seconds()) {
                continue;
            }
            let month = crate::time::now().chars().take(7).collect::<String>();
            let spent = quotas(state.app_dir(), &month);
            if spent
                .get(&plugin)
                .is_some_and(|count| audience::is_short(count))
            {
                continue;
            }
            let turn = Turn {
                app,
                state: &state,
                space: &id,
                name: &name,
                plugin: &plugin,
            };
            turn.take(turns, &settings, pins.as_deref());
        }
    }
}

/// The plugins a space's doors go out through, when something is out through
/// them with a link to be asked by. Nobody writes under what is not out, and
/// a space another machine holds is listened to there.
fn publishers(state: &AppState, space: &str) -> Result<BTreeSet<String>> {
    if elsewhere(state, space)? {
        return Ok(BTreeSet::new());
    }
    let conn = desk::to_read(state, space)?;
    let profile_id = crate::actions::active_profile_id(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    let named: BTreeSet<String> = config
        .work_kinds
        .iter()
        .flat_map(|kind| &kind.release_kinds)
        .filter_map(|door| door.publisher.clone())
        .collect();
    let today = crate::time::today(&conn);
    let mut found = BTreeSet::new();
    for plugin in named {
        if !crate::plugin::settings::kept(&conn, &plugin)?.enabled {
            continue;
        }
        if through(&conn, &plugin, &today)?.iter().any(is_counted) {
            found.insert(plugin);
        }
    }
    Ok(found)
}

fn elsewhere(state: &AppState, space: &str) -> Result<bool> {
    let folder = crate::space::registry::folder(&state.app(), state.app_dir(), space)?;
    Ok(matches!(
        crate::space::lock::check(&folder),
        crate::space::lock::Hold::Elsewhere(_)
    ))
}

/// One plugin's turn in one space.
struct Turn<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    space: &'a str,
    name: &'a str,
    plugin: &'a str,
}

impl Turn<'_> {
    fn take(&self, turns: &mut Turns, settings: &BackgroundSettings, pins: Option<&str>) {
        let language = self.app.state::<crate::tray::Words>().language();
        let today = crate::time::today(&self.state.app());
        let mut news = Vec::new();
        let mut failed = None;
        if settings.comments > 0 {
            match self.read(&today, &language) {
                Ok(heard) => news.extend(heard),
                Err(cause) => failed = Some((Chore::Comments, cause)),
            }
        }
        // Signed out for one is signed out for the other: not asked twice.
        if failed.is_none()
            && let Some(since) = pins
        {
            match self.pin(&today, since, &language) {
                Ok(pinned) => news.extend(pinned),
                Err(cause) => failed = Some((Chore::Pins, cause)),
            }
        }
        if let Some((chore, cause)) = &failed {
            crate::log::warn(
                "audience",
                &format!("{} {chore:?} failed: {cause}", self.plugin),
            );
        }
        let is_news = turns
            .took(
                self.state.app_dir(),
                self.space,
                self.plugin,
                failed.is_none(),
                seconds(),
            )
            .unwrap_or_else(|cause| {
                crate::log::warn("audience", &format!("a turn was not kept: {cause}"));
                false
            });
        if is_news && let Some((chore, cause)) = failed {
            news.push(News::Failed {
                chore,
                cause: cause.to_string(),
            });
        }
        say(
            self.app,
            news.into_iter()
                .map(|one| Told::new(self.space, self.name, one))
                .collect(),
        );
    }

    /// What the run is followed under: shown among what is going, and stopped
    /// as any other.
    fn run(&self, what: &str) -> String {
        format!("audience/{what}/{}/{}", self.space, self.plugin)
    }

    fn read(&self, today: &str, language: &str) -> Result<Option<News>> {
        let before = crate::time::now();
        let read = comments::read_into(
            self.app,
            self.state,
            self.space,
            self.plugin,
            today,
            &self.run("comments"),
            Some(language),
        )?;
        let changed = read.new + read.answered + read.edited + read.linked > 0;
        if !changed {
            return Ok(None);
        }
        // Those that wait, not all that came: a first read brings in years of
        // comments the channel answered long ago.
        let conn = desk::to_read(self.state, self.space)?;
        let profile_id = crate::actions::active_profile_id(&conn)?;
        let waiting = comment::waiting_since(&conn, &profile_id, self.plugin, &before)?;
        Ok(Some(News::Comments {
            waiting: u32::try_from(waiting.len()).unwrap_or(u32::MAX),
            latest: waiting
                .into_iter()
                .next()
                .map(|one| HeardComment::of(&conn, one)),
        }))
    }

    /// Put up the pinned comments that are not there yet, of what went out
    /// since the person asked for it. One that is there with other words is
    /// left: which of the two is right is the person's to say.
    fn pin(&self, today: &str, since: &str, language: &str) -> Result<Option<News>> {
        let from = crate::layout::shift_date(today, -PINNED_WITHIN_DAYS)?;
        let from = from.as_str().max(since);
        let any = through(&*desk::to_read(self.state, self.space)?, self.plugin, today)?
            .iter()
            .any(|item| is_counted(item) && went_out_since(item, from));
        if !any {
            return Ok(None);
        }
        let ask = Ask {
            space: self.space,
            executable: self.plugin,
            today,
            from: Some(from),
            language: Some(language),
        };
        let run = self.run("pins");
        let missing: Vec<PinChoice> = pins_run(self.app, self.state, &ask, None, &run)?
            .pins
            .into_iter()
            .filter(|pin| pin.how == "post")
            .map(|pin| PinChoice {
                release: pin.release,
                how: pin.how,
                comment: None,
            })
            .collect();
        if missing.is_empty() {
            return Ok(None);
        }
        let put = pins_run(self.app, self.state, &ask, Some(&missing), &run)?;
        let conn = desk::to_read(self.state, self.space)?;
        let works: Vec<WentOut> = put
            .pins
            .into_iter()
            .filter_map(|pin| {
                let release = crate::release::get(&conn, &pin.release).ok().flatten()?;
                Some(WentOut::of(&conn, &release))
            })
            .collect();
        Ok((!works.is_empty()).then_some(News::Pinned { works }))
    }
}

/// Whether the pinned comments of the open space go up by themselves through
/// `executable`.
#[tauri::command]
pub fn pins_by_themselves(state: State<'_, AppState>, executable: String) -> bool {
    background::settings(state.app_dir())
        .pins_since(&state.space_id(), &executable)
        .is_some()
}

/// Have the pinned comments of what goes out from today on put up by
/// themselves, or not. Kept on this machine: two that both did it would put
/// each up twice.
#[tauri::command]
pub fn set_pins_by_themselves(
    state: State<'_, AppState>,
    executable: String,
    on: bool,
) -> Result<()> {
    let space = state.space_id();
    let since = on.then(|| crate::time::today(&state.app()));
    let mut settings = background::settings(state.app_dir());
    settings.set_pins(&space, &executable, since);
    background::set_settings(state.app_dir(), &settings)
}
