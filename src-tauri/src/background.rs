//! What kilna does by itself, with nobody at the window (v1.13, ADR 0170).
//!
//! One thread of the backend asks every half minute what has come due, in
//! every space of this machine: a release whose moment has passed, the week
//! ahead once a day, the rules for the cloud every six hours. Until now each
//! was a timer of the page, which knows the open space alone.
//!
//! What came of it is said by the page, in its language: it is laid in the
//! [`Outbox`] and an event says there is something in it. A page not yet
//! listening - the first look is made while it loads - takes it when it is.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::actions;
use crate::audience::QuietHours;
use crate::error::Result;
use crate::register::gathered;
use crate::release::ScheduledRelease;
use crate::space::{self, Folder, Space};
use crate::state::{self, AppState};

/// How long after the start the other spaces are first looked into: the
/// opening is busy enough without them.
const OTHERS_AFTER: Duration = Duration::from_secs(90);
/// How long after a space was opened its rules for the cloud are first looked
/// at, and how often after that.
const OFFLOAD_AFTER: Duration = Duration::from_secs(60);
const OFFLOAD_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How long after the start the texts are first counted for the register, and
/// how often at most while they change (v1.38).
const GATHER_AFTER: Duration = Duration::from_secs(60);
const GATHER_EVERY: Duration = Duration::from_secs(5 * 60);

/// What this machine lets kilna do with its window closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundSettings {
    /// A window closed goes behind the tray, and kilna stays.
    pub tray: bool,
    /// The person was told, the first time, that it stayed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// How often the audience's comments are read, in minutes; nought is
    /// never (v1.14).
    pub comments: u32,
    /// The hours nothing is read or put up in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet: Option<QuietHours>,
    /// How many messages the system is given an hour; nought is no limit
    /// (v1.15).
    pub messages: u32,
    /// The spaces whose pinned comments go up by themselves: by space and
    /// plugin, the day it was asked for.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pins: BTreeMap<String, BTreeMap<String, String>>,
}

impl BackgroundSettings {
    /// Since which day the pinned comments of what goes out through `plugin`
    /// are put up by themselves; none when they are not.
    pub fn pins_since(&self, space: &str, plugin: &str) -> Option<&str> {
        self.pins.get(space)?.get(plugin).map(String::as_str)
    }

    pub fn set_pins(&mut self, space: &str, plugin: &str, since: Option<String>) {
        let own = self.pins.entry(space.to_owned()).or_default();
        match since {
            Some(since) => {
                // Asked again, it goes on from where it was asked first.
                own.entry(plugin.to_owned()).or_insert(since);
            }
            None => {
                own.remove(plugin);
            }
        }
        if own.is_empty() {
            self.pins.remove(space);
        }
    }
}

impl Default for BackgroundSettings {
    fn default() -> Self {
        Self {
            // Many a Linux desktop shows no tray at all, and a window gone
            // behind one that is not there is a window lost.
            tray: !cfg!(target_os = "linux"),
            told: false,
            comments: crate::audience::EVERY,
            quiet: None,
            messages: 10,
            pins: BTreeMap::new(),
        }
    }
}

const FILE: &str = "background.json";

/// The settings, as kept beside the application.
pub fn settings(app_dir: &Path) -> BackgroundSettings {
    std::fs::read_to_string(app_dir.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn set_settings(app_dir: &Path, wanted: &BackgroundSettings) -> Result<()> {
    std::fs::create_dir_all(app_dir)?;
    std::fs::write(app_dir.join(FILE), serde_json::to_string_pretty(wanted)?)?;
    Ok(())
}

/// A release that went out by itself, for the window to say so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct WentOut {
    pub work_id: String,
    pub title: String,
    /// Where it is, when it has its link.
    pub url: Option<String>,
    /// The file of the work's cover.
    pub picture: Option<String>,
}

impl WentOut {
    pub fn of(conn: &Connection, release: &crate::release::Release) -> Self {
        Self {
            title: crate::journal::work_title(conn, &release.work_id).unwrap_or_default(),
            url: release.url.clone(),
            picture: picture_of(conn, &release.work_id),
            work_id: release.work_id.clone(),
        }
    }
}

/// The file of a work's cover, for a message to show.
pub fn picture_of(conn: &Connection, work_id: &str) -> Option<String> {
    crate::asset::cover_of(conn, work_id)
        .ok()
        .flatten()
        .map(|cover| cover.path)
}

/// A comment that came in and waits, for the window to say so (v1.15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct HeardComment {
    pub id: String,
    pub author: Option<String>,
    pub body: String,
    /// The work it is under, by its title.
    pub title: Option<String>,
    pub url: Option<String>,
    pub picture: Option<String>,
}

impl HeardComment {
    pub fn of(conn: &Connection, comment: crate::comment::Comment) -> Self {
        let work = comment.work_id.as_deref();
        Self {
            title: work.and_then(|id| crate::journal::work_title(conn, id)),
            picture: work.and_then(|id| picture_of(conn, id)),
            id: comment.id,
            author: comment.author,
            body: comment.body,
            url: comment.url,
        }
    }
}

/// What a look in the background could not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "BackgroundChore")]
pub enum Chore {
    /// Marking out what went out.
    Due,
    /// Looking over the week ahead.
    Week,
    /// Reading what the audience wrote.
    Comments,
    /// Putting up the pinned comments.
    Pins,
}

/// Something the background has for the window.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename = "BackgroundEvent")]
pub enum News {
    /// The day turned: what the window shows of today is yesterday's.
    Day,
    /// Releases were marked out, their moment having come.
    WentOut { works: Vec<WentOut> },
    /// The week was looked over: warnings stand in the history, and these
    /// releases go out tomorrow unready.
    Unready { tomorrow: Vec<ScheduledRelease> },
    /// The audience's comments were read, and something came of it: so many
    /// came in and wait, and this is the latest of them.
    Comments {
        waiting: u32,
        latest: Option<HeardComment>,
    },
    /// Pinned comments were put up under these.
    Pinned { works: Vec<WentOut> },
    /// It is time to look at the rules for the cloud. The window's to do: a
    /// file freed is kept by its picture, which only the window can draw.
    Offload,
    /// The window went behind the tray with nothing going, for the first time.
    Stayed,
    /// Something could not be done; said once, until it works again.
    Failed { chore: Chore, cause: String },
}

/// A piece of news and the space it is of.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "BackgroundNews")]
pub struct Told {
    pub space_id: String,
    /// The space's name.
    pub space: String,
    /// Whether it is the one open in the window, as it is taken.
    pub here: bool,
    pub news: News,
}

impl Told {
    pub fn new(space_id: &str, space: &str, news: News) -> Self {
        Self {
            space_id: space_id.to_owned(),
            space: space.to_owned(),
            here: false,
            news,
        }
    }
}

/// What waits for the window to say it.
#[derive(Default)]
pub struct Outbox(Mutex<Vec<Told>>);

impl Outbox {
    pub fn put(&self, told: Vec<Told>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(told);
    }

    /// Everything waiting, handed over once.
    pub fn take(&self, open: &str) -> Vec<Told> {
        let mut waiting =
            std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        for told in &mut waiting {
            told.here = told.space_id == open;
        }
        waiting
    }
}

/// What the background remembers between two looks.
pub struct Rounds {
    began: Instant,
    /// The day the window was last told of.
    day: Option<String>,
    /// The day each space's week was last looked over, by the space and, for
    /// the open one, its profile: a profile taken up has a week of its own.
    swept: HashMap<String, String>,
    /// The open space, and when its rules for the cloud are next looked at.
    offload: Option<(String, Instant)>,
    /// What the texts were last counted for: the space and profile, the last
    /// change they had seen, and when.
    gathered: Option<(String, i64, Instant)>,
    /// What failed and was said, so it is not said every half minute.
    failed: HashSet<(String, Chore)>,
}

impl Rounds {
    pub fn new(at: Instant) -> Self {
        Self {
            began: at,
            day: None,
            swept: HashMap::new(),
            offload: None,
            gathered: None,
            failed: HashSet::new(),
        }
    }

    /// One look round, on the person's own `today`: the open space, the others
    /// with a release whose moment has come, and one at most of those whose
    /// week was not looked over yet - so that a machine with many spaces is not
    /// kept busy by all of them at once.
    pub fn look(&mut self, state: &AppState, today: &str, at: Instant) -> Vec<Told> {
        let mut told = Vec::new();
        self.look_at_open(state, today, at, &mut told);
        if let Err(cause) = self.gather(state, at) {
            crate::log::warn("register", &format!("could not gather words: {cause}"));
        }
        if at.duration_since(self.began) >= OTHERS_AFTER {
            let (swept, new): (Vec<_>, Vec<_>) = others(state)
                .into_iter()
                .partition(|space| self.swept.get(&space.id).is_some_and(|day| day == today));
            for space in &swept {
                if space::peek(space).is_some_and(|conn| has_due(&conn, today)) {
                    self.look_at_other(space, today, &mut told);
                }
            }
            for space in &new {
                if self.look_at_other(space, today, &mut told) {
                    break;
                }
            }
        }
        told
    }

    fn look_at_open(&mut self, state: &AppState, today: &str, at: Instant, told: &mut Vec<Told>) {
        let id = state.space_id();
        let mut say = |news| told.push(Told::new(&id, "", news));
        if self.day.as_deref() != Some(today) {
            if self.day.is_some() {
                say(News::Day);
            }
            self.day = Some(today.to_owned());
        }
        // Held by another machine it is read, not written: that machine's
        // kilna looks after it.
        if state.held_by().is_some() {
            return;
        }
        match self.offload.take() {
            Some((of, due)) if of == id => {
                let ready = at >= due;
                if ready {
                    say(News::Offload);
                }
                self.offload = Some((of, if ready { at + OFFLOAD_EVERY } else { due }));
            }
            _ => self.offload = Some((id.clone(), at + OFFLOAD_AFTER)),
        }
        let conn = state.conn();
        // Taken under the connection's lock: the space cannot change under it.
        if state.space_id() != id {
            return;
        }
        let profile = actions::active_profile_id(&conn).unwrap_or_default();
        for news in self.tend(&id, &format!("{id}/{profile}"), &conn, today) {
            told.push(Told::new(&id, "", news));
        }
    }

    /// Read the open space's texts for the words they lean on (ADR 0196),
    /// when something in it has changed since they were last read. The space
    /// is free while the words are counted.
    fn gather(&mut self, state: &AppState, at: Instant) -> Result<()> {
        if at.duration_since(self.began) < GATHER_AFTER || state.held_by().is_some() {
            return Ok(());
        }
        let id = state.space_id();
        let read = {
            let conn = state.conn();
            if state.space_id() != id {
                return Ok(());
            }
            let profile = actions::active_profile_id(&conn)?;
            let of = format!("{id}/{profile}");
            let change = crate::operation::last_seq(&conn)?;
            if self.gathered.as_ref().is_some_and(|(was, seen, when)| {
                *was == of && (*seen == change || at.duration_since(*when) < GATHER_EVERY)
            }) {
                return Ok(());
            }
            self.gathered = Some((of, change, at));
            if crate::profile::config_for(&conn, &profile)?.gather_words == Some(false) {
                return Ok(());
            }
            let texts = gathered::texts(&conn, &profile)?;
            if gathered::is_counted(&conn, &profile, &texts)? {
                return gathered::looked(&conn, &profile, &crate::time::now());
            }
            (profile, texts)
        };
        let (profile, texts) = read;
        let found = texts.count();
        let conn = state.conn();
        if state.space_id() != id {
            return Ok(());
        }
        gathered::keep(&conn, &profile, &texts, &found, &crate::time::now())
    }

    /// Look after a space that is not open. Whether it was opened for it.
    fn look_at_other(&mut self, space: &Space, today: &str, told: &mut Vec<Told>) -> bool {
        match state::visit(&Folder::new(&space.path)) {
            Ok(Some(visit)) => {
                for news in self.tend(&space.id, &space.id, visit.conn(), today) {
                    // Nobody is at that space to do anything about a failure;
                    // it is in the log, and is said when the space is opened.
                    if !matches!(news, News::Failed { .. }) {
                        told.push(Told::new(&space.id, &space.name, news));
                    }
                }
                true
            }
            // Another machine has it: looked at again the next time round.
            Ok(None) => false,
            Err(cause) => {
                crate::log::warn(
                    "background",
                    &format!("{} could not be looked after: {cause}", space.name),
                );
                // Not tried again until tomorrow, or every half minute would
                // be spent on it.
                self.swept.insert(space.id.clone(), today.to_owned());
                false
            }
        }
    }

    /// Do in one space what has come due there.
    fn tend(&mut self, id: &str, week_of: &str, conn: &Connection, today: &str) -> Vec<News> {
        let mut news = Vec::new();
        let due = actions::release::mark_due(conn, &crate::time::now(), today);
        if let Some(out) = self.settled(id, Chore::Due, due, &mut news)
            && !out.is_empty()
        {
            let works = out
                .into_iter()
                .map(|release| WentOut::of(conn, &release))
                .collect();
            news.push(News::WentOut { works });
        }
        if self.swept.get(week_of).is_none_or(|day| day != today) {
            self.swept.insert(week_of.to_owned(), today.to_owned());
            let week = actions::release::warn_unready(conn, today);
            if let Some(week) = self.settled(id, Chore::Week, week, &mut news)
                && week.standing > 0
            {
                news.push(News::Unready {
                    tomorrow: week.tomorrow,
                });
            }
        }
        news
    }

    /// What a chore came to; a failure is written down and said once.
    fn settled<T>(
        &mut self,
        id: &str,
        chore: Chore,
        done: Result<T>,
        news: &mut Vec<News>,
    ) -> Option<T> {
        let key = (id.to_owned(), chore);
        match done {
            Ok(done) => {
                self.failed.remove(&key);
                Some(done)
            }
            Err(cause) => {
                if self.failed.insert(key) {
                    crate::log::warn("background", &format!("{chore:?} failed: {cause}"));
                    news.push(News::Failed {
                        chore,
                        cause: cause.to_string(),
                    });
                }
                None
            }
        }
    }
}

/// The spaces besides the open one that are looked after: in reach, and not
/// put aside.
pub fn others(state: &AppState) -> Vec<Space> {
    space::others(&state.app(), state.app_dir(), &state.space_id())
        .into_iter()
        .filter(|space| space.trashed_at.is_none())
        .collect()
}

/// Whether a space, as it stands, has a release whose moment has come. One of
/// an older schema that cannot say is taken to have none.
fn has_due(conn: &Connection, today: &str) -> bool {
    actions::active_profile_id(conn)
        .and_then(|profile| crate::studio::due(conn, &profile, &crate::time::now(), today))
        .is_ok_and(|due| !due.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::lock;

    const TODAY: &str = "2026-12-22";

    /// The kinds of what was told, with the space each is of.
    fn kinds(told: &[Told]) -> Vec<(String, String)> {
        told.iter()
            .map(|one| {
                let kind = serde_json::to_value(&one.news).unwrap()["kind"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                (one.space.clone(), kind)
            })
            .collect()
    }

    /// An application with two spaces, the first of them open, each with a
    /// release booked at its place for a day that has passed.
    struct Stand {
        dir: tempfile::TempDir,
        state: AppState,
        other: Folder,
    }

    fn stand() -> Stand {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::start(dir.path(), None).unwrap();
        space::create(
            &state.app(),
            dir.path(),
            &space::NewSpace {
                name: "North coast".into(),
                kind: "music".into(),
                colour: None,
                mark: None,
                type_id: None,
            },
            None,
        )
        .unwrap();
        let other = others(&state).pop().expect("a second space");
        let other = Folder::new(&other.path);
        book(&state.conn());
        let visit = state::visit(&other).unwrap().expect("nobody holds it");
        book(visit.conn());
        drop(visit);
        Stand { dir, state, other }
    }

    fn book(conn: &Connection) {
        let profile = actions::active_profile_id(conn).unwrap();
        conn.execute(
            "INSERT INTO work (id, profile_id, title, kind, status, created_at, updated_at)
             VALUES ('w', ?1, 'Paper Lanterns', 'video', 'draft', ?2, ?2)",
            [&profile, "2026-12-01T10:00:00.000Z"],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO release (id, work_id, kind, status, scheduled_at, url, created_at, updated_at)
             VALUES ('r', 'w', 'youtube', 'planned', '2026-12-20',
                     'https://youtu.be/abcdefghijk', ?1, ?1)",
            ["2026-12-01T10:00:00.000Z"],
        )
        .unwrap();
    }

    fn status(conn: &Connection) -> String {
        conn.query_row("SELECT status FROM release WHERE id = 'r'", [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    #[test]
    fn the_texts_are_counted_when_they_have_changed() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::start(dir.path(), None).unwrap();
        let profile = actions::active_profile_id(&state.conn()).unwrap();
        let counted = || {
            gathered::read(&state.conn(), &profile, &crate::time::now())
                .unwrap()
                .counted_at
        };
        let began = Instant::now();
        let mut rounds = Rounds::new(began);
        rounds.look(&state, TODAY, began);
        assert_eq!(counted(), None, "the start is left alone");
        rounds.look(&state, TODAY, began + GATHER_AFTER);
        let first = counted().expect("the texts were counted");

        // Nothing changed, then something did - too soon, and in its time.
        std::thread::sleep(Duration::from_millis(5));
        let after = began + GATHER_AFTER + GATHER_EVERY;
        rounds.look(&state, TODAY, after);
        assert_eq!(counted().as_ref(), Some(&first));
        actions::register::dismiss_gathered(&state.conn(), "lantern").unwrap();
        rounds.look(&state, TODAY, began + GATHER_AFTER * 2);
        assert_eq!(counted().as_ref(), Some(&first));
        rounds.look(&state, TODAY, after);
        assert_ne!(counted(), Some(first));
    }

    #[test]
    fn what_came_due_is_marked_in_every_space_and_said_once() {
        let stand = stand();
        let began = Instant::now();
        let mut rounds = Rounds::new(began);

        let told = rounds.look(&stand.state, TODAY, began);
        assert!(
            kinds(&told).contains(&(String::new(), "wentOut".into())),
            "{told:?}"
        );
        assert_eq!(status(&stand.state.conn()), "released");
        let other = || rusqlite::Connection::open(stand.other.database()).unwrap();
        assert_eq!(status(&other()), "planned", "the start is left alone");

        let later = began + OTHERS_AFTER;
        let told = rounds.look(&stand.state, TODAY, later);
        assert!(
            kinds(&told).contains(&("North coast".into(), "wentOut".into())),
            "{told:?}"
        );
        assert_eq!(status(&other()), "released");
        assert!(lock::read(&stand.other).is_none(), "the space is let go");

        let again = rounds.look(&stand.state, TODAY, later);
        assert!(
            !kinds(&again).iter().any(|(_, kind)| kind == "wentOut"),
            "{again:?}"
        );
        drop(stand.dir);
    }

    #[test]
    fn a_space_another_machine_holds_is_left_to_it() {
        let stand = stand();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let hold = lock::Holder {
            machine: "the other desk".into(),
            since: now,
            beat: now,
        };
        let file = stand.other.path().join(lock::LOCK_FILE);
        std::fs::write(&file, serde_json::to_string(&hold).unwrap()).unwrap();

        let began = Instant::now();
        let mut rounds = Rounds::new(began);
        let told = rounds.look(&stand.state, TODAY, began + OTHERS_AFTER);
        assert!(told.iter().all(|one| one.space.is_empty()), "{told:?}");
        assert_eq!(lock::read(&stand.other), Some(hold));

        // Let go of there, it is looked after here at the next round.
        std::fs::remove_file(&file).unwrap();
        let told = rounds.look(&stand.state, TODAY, began + OTHERS_AFTER);
        assert!(kinds(&told).contains(&("North coast".into(), "wentOut".into())));
    }

    #[test]
    fn a_hold_a_crash_left_is_let_go_and_a_live_one_of_this_machine_is_not() {
        let stand = stand();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let file = stand.other.path().join(lock::LOCK_FILE);
        for (beat, stays) in [(now - 3600, false), (now, true)] {
            let hold = lock::Holder {
                machine: lock::machine(),
                since: beat,
                beat,
            };
            std::fs::write(&file, serde_json::to_string(&hold).unwrap()).unwrap();
            drop(state::visit(&stand.other).unwrap().expect("ours to open"));
            assert_eq!(file.exists(), stays, "beat at {beat}");
        }
    }

    #[test]
    fn a_new_day_and_the_rules_for_the_cloud_come_round() {
        let stand = stand();
        let began = Instant::now();
        let mut rounds = Rounds::new(began);
        let mut heard = |day: &str, at: Instant| {
            kinds(&rounds.look(&stand.state, day, at))
                .into_iter()
                .map(|(_, kind)| kind)
                .filter(|kind| kind == "day" || kind == "offload")
                .collect::<Vec<_>>()
        };
        assert!(heard(TODAY, began).is_empty(), "the day it opened on");
        assert_eq!(heard(TODAY, began + OFFLOAD_AFTER), ["offload"]);
        assert!(heard(TODAY, began + OFFLOAD_AFTER * 2).is_empty());
        assert_eq!(heard("2026-12-23", began + OFFLOAD_AFTER * 3), ["day"]);
        assert_eq!(
            heard("2026-12-23", began + OFFLOAD_AFTER + OFFLOAD_EVERY),
            ["offload"]
        );
    }

    #[test]
    fn news_is_handed_over_once_and_says_whether_it_is_of_the_open_space() {
        let outbox = Outbox::default();
        outbox.put(vec![
            Told::new("a", "", News::Day),
            Told::new("b", "North coast", News::Day),
        ]);
        let taken: Vec<bool> = outbox.take("a").iter().map(|one| one.here).collect();
        assert_eq!(taken, [true, false]);
        assert!(outbox.take("a").is_empty());
    }

    #[test]
    fn pins_are_asked_for_by_space_and_plugin_from_the_day_they_were() {
        let mut kept = BackgroundSettings::default();
        kept.set_pins("a", "p", Some("2026-12-22".into()));
        kept.set_pins("a", "p", Some("2026-12-30".into()));
        assert_eq!(kept.pins_since("a", "p"), Some("2026-12-22"));
        assert_eq!(kept.pins_since("b", "p"), None);
        kept.set_pins("a", "p", None);
        assert_eq!(kept, BackgroundSettings::default());
    }

    #[test]
    fn the_settings_are_kept_and_a_file_that_cannot_be_read_is_the_default() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(settings(dir.path()), BackgroundSettings::default());
        let wanted = BackgroundSettings {
            tray: false,
            told: true,
            ..BackgroundSettings::default()
        };
        set_settings(dir.path(), &wanted).unwrap();
        assert_eq!(settings(dir.path()), wanted);
        std::fs::write(dir.path().join(FILE), "{").unwrap();
        assert_eq!(settings(dir.path()), BackgroundSettings::default());
    }
}
