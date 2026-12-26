//! The bell: what asks to be looked at, across the spaces of this machine
//! (v1.11, ADR 0168).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Emitter, Manager, State};

use crate::background::others;
use crate::error::Result;
use crate::journal;
use crate::news::{self, Found, Shelf};
use crate::notices::{self, Notice, Place, Seen as SeenNotice, Source};
use crate::packs::Read;
use crate::playlist::{self, checks};
use crate::profile::config::Label;
use crate::space::{self, Space};
use crate::state::AppState;

/// The event that says the notices are not what they were.
pub const EVENT: &str = "app:notices";

/// How often the databases are looked at. A look is two file stamps for each
/// space; a database is read only when its stamp moved.
const LOOK_EVERY: Duration = Duration::from_secs(2);

fn of_other(space: &Space) -> Vec<Notice> {
    space::peek(space).map_or_else(Vec::new, |conn| {
        notices::of_space(
            &conn,
            Place {
                id: &space.id,
                name: &space.name,
                here: false,
            },
        )
    })
}

fn of_open(state: &AppState) -> Vec<Notice> {
    let id = state.space_id();
    notices::of_space(
        &state.conn(),
        Place {
            id: &id,
            // The window names the open space itself.
            name: "",
            here: true,
        },
    )
}

/// What asks to be looked at, in the open space and in the others, newest
/// first, with how much of each is new.
#[tauri::command(async)]
pub fn list_notices(state: State<'_, AppState>) -> Result<Vec<Notice>> {
    let found = every(state.inner())?;
    notices::told(&state.app(), found)
}

/// Every notice of every space of this machine, newest first.
pub(super) fn every(state: &AppState) -> Result<Vec<Notice>> {
    let mut found = of_open(state);
    let others = others(state);
    for space in &others {
        found.extend(of_other(space));
    }
    let open = state.space_id();
    let places: Vec<Place<'_>> = others
        .iter()
        .map(|space| Place {
            id: &space.id,
            name: &space.name,
            here: false,
        })
        .chain([Place {
            id: &open,
            name: "",
            here: true,
        }])
        .collect();
    found.extend(news::notices(&state.app(), &places)?);
    found.sort_by(|left, right| right.at.cmp(&left.at).then_with(|| left.id.cmp(&right.id)));
    Ok(found)
}

/// Keep that these were seen. A warning of the open space is seen in its
/// history as well, which has counted it unread since before the bell did.
#[tauri::command]
pub fn see_notices(state: State<'_, AppState>, seen: Vec<SeenNotice>) -> Result<()> {
    notices::see(&state.app(), &seen)?;
    let space_id = state.space_id();
    let conn = state.conn();
    for line in seen
        .iter()
        .filter_map(|one| notices::line_of(&one.id, &space_id))
    {
        journal::mark_one_read(&conn, line)?;
    }
    Ok(())
}

/// Hear no more of a source, or hear it again.
#[tauri::command]
pub fn quiet_notices(state: State<'_, AppState>, source: Source, quiet: bool) -> Result<()> {
    notices::quiet(&state.app(), source, quiet)?;
    // What was not looked for while it was silent is looked for now.
    if !quiet && matches!(source, Source::Packs | Source::Updates) {
        super::updates::look_again();
    }
    Ok(())
}

/// The sources silenced.
#[tauri::command]
pub fn quieted_notices(state: State<'_, AppState>) -> Result<BTreeSet<Source>> {
    notices::quieted(&state.app())
}

/// When a space's database was last written: the file and its log. An empty
/// log is no log - reading a space makes one.
type Stamp = [Option<(SystemTime, u64)>; 2];

fn stamp(folder: &Path) -> Stamp {
    let of = |name: String| {
        let meta = std::fs::metadata(folder.join(name)).ok()?;
        (meta.len() > 0).then_some((meta.modified().ok()?, meta.len()))
    };
    [
        of(crate::db::DATABASE_FILE.to_owned()),
        of(format!("{}-wal", crate::db::DATABASE_FILE)),
    ]
}

/// What the look before knew of a space: its stamp, and its notices as the
/// window would be told them.
type Known = HashMap<String, (Stamp, String)>;

/// Read again the spaces that were written since the last look, and say
/// whether what they have to say changed. The ones written are left in
/// `written`.
fn look(state: &AppState, known: &mut Known, written: &mut BTreeSet<String>) -> bool {
    let open = state.space_id();
    let mut spaces: Vec<(String, std::path::PathBuf, Option<Space>)> = others(state)
        .into_iter()
        .map(|space| (space.id.clone(), space.path.clone().into(), Some(space)))
        .collect();
    spaces.push((open, state.folder().path().to_path_buf(), None));

    let mut changed = false;
    let before = known.len();
    known.retain(|id, _| spaces.iter().any(|(kept, ..)| kept == id));
    changed |= known.len() != before;
    for (id, folder, other) in spaces {
        // The stamp first: a write during the reading is found by the next
        // look rather than lost.
        let stamp = stamp(&folder);
        if known.get(&id).is_some_and(|(kept, _)| *kept == stamp) {
            continue;
        }
        written.insert(id.clone());
        let found = other.as_ref().map_or_else(|| of_open(state), of_other);
        let said = found
            .iter()
            .map(|notice| format!("{} {} {}\n", notice.id, notice.count, notice.at))
            .collect::<String>();
        changed |= known.get(&id).is_none_or(|(_, kept)| *kept != said);
        known.insert(id, (stamp, said));
    }
    changed
}

/// How long a space written to is let be before it is read whole for its
/// findings: a run writes many times a minute, and each reading holds every
/// pack against every style.
const FIND_EVERY: Duration = Duration::from_secs(10);

/// Raised when what the spaces are held against changed: the packs were read.
static EVERY_SPACE: AtomicBool = AtomicBool::new(false);

/// Have the findings of every space worked out again.
pub(super) fn look_at_every_space() {
    EVERY_SPACE.store(true, Ordering::SeqCst);
}

/// Say that the notices are not what they were.
pub(super) fn changed(app: &AppHandle) {
    say(app, false);
}

/// Say that the open space was written with nobody at the window: from the
/// phone.
pub(super) fn written(app: &AppHandle) {
    say(app, true);
}

/// `is_written`: whether more than the notices is to be read again.
fn say(app: &AppHandle, is_written: bool) {
    let _ = app.emit(EVENT, is_written);
    super::telegram::look(app);
}

/// Whether nobody is looking at the window: hidden, minimised, or under
/// another program.
pub(super) fn is_away(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_none_or(|window| {
        !window.is_visible().unwrap_or(true)
            || window.is_minimized().unwrap_or(false)
            || !window.is_focused().unwrap_or(true)
    })
}

/// The profile's list of skills, by its field in the document.
const SKILLS: &str = "prompts";

/// What of a space is found by comparing rather than read off a row, each
/// under the shelf it goes to. A question the space cannot answer - its
/// schema is older - is left out, and what was found before stands.
fn findings(
    conn: &rusqlite::Connection,
    packs: Option<&Read>,
    today: &str,
) -> Vec<(Source, &'static str, Vec<Found>)> {
    let Ok(profile_id) = crate::actions::active_profile_id(conn) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut keep = |source, kind, looked: Result<Vec<Found>>| {
        if let Ok(looked) = looked {
            found.push((source, kind, looked));
        }
    };
    if let Some(packs) = packs {
        keep(
            Source::Packs,
            "update",
            crate::packs::newer(conn, packs).map(|entries| {
                entries
                    .into_iter()
                    .map(|entry| {
                        Found::new(format!("{}@{}", entry.id, entry.version), Some(entry.title))
                    })
                    .collect()
            }),
        );
    }
    // The skills are answered on a screen of their own.
    if let Ok(offers) = crate::profile::shipped::offers(conn, &profile_id) {
        let (skills, words): (Vec<_>, Vec<_>) = offers
            .into_iter()
            .map(|offer| {
                // The version is in the key: a later one is offered anew.
                let digest = crate::origin::digest(&offer.standard);
                let thing = format!("{}/{}@{digest}", offer.collection, offer.key);
                (offer.collection == SKILLS, Found::new(thing, None))
            })
            .partition(|(skill, _)| *skill);
        let bare = |some: Vec<(bool, Found)>| some.into_iter().map(|(_, one)| one).collect();
        keep(Source::Methods, "skills", Ok(bare(skills)));
        keep(Source::Methods, "profile", Ok(bare(words)));
    }
    keep(
        Source::Playlists,
        "check",
        to_put_right(conn, &profile_id, today),
    );
    keep(
        Source::Playlists,
        "unsorted",
        playlist::unsorted(conn, &profile_id).map(|items| {
            items
                .into_iter()
                .map(|one| one.item)
                .filter(|item| item.status == crate::release::RELEASED)
                .map(|item| Found::new(item.release_id, Some(Label::One(item.title))))
                .collect()
        }),
    );
    keep(
        Source::Playlists,
        "apart",
        apart_from_channel(conn, &profile_id),
    );
    found
}

fn to_put_right(conn: &rusqlite::Connection, profile_id: &str, today: &str) -> Result<Vec<Found>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let excerpts = checks::excerpts(&config);
    let mut found = Vec::new();
    let views = playlist::views(conn, profile_id)?;
    let featured = playlist::channel::featured(conn, profile_id, &views)?;
    for view in views {
        let shown = featured.get(&view.playlist.id).copied();
        for check in checks::checks_of(&view, &excerpts, today, shown) {
            found.push(Found::new(
                format!("{}:{}", view.playlist.id, check.complaint()),
                Some(Label::One(view.playlist.title.clone())),
            ));
        }
    }
    Ok(found)
}

/// The playlists that stand one way here and another on their channel, as it
/// was last read - through a plugin a door still goes out by.
fn apart_from_channel(conn: &rusqlite::Connection, profile_id: &str) -> Result<Vec<Found>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let named = |plugin: &str| {
        config
            .work_kinds
            .iter()
            .flat_map(|kind| &kind.release_kinds)
            .any(|door| door.publisher.as_deref() == Some(plugin))
    };
    Ok(playlist::channel::apart(conn, profile_id)?
        .into_iter()
        .filter(|channel| named(&channel.plugin))
        .flat_map(|channel| channel.apart)
        .filter_map(|one| {
            let thing = one.playlist_id.or_else(|| one.page.map(|page| page.id))?;
            Some(Found::new(thing, Some(Label::One(one.title))))
        })
        .collect())
}

/// Read a space whole and keep what was found in it. Whether anything came
/// or went. Through a connection of its own, for reading only: the window's
/// is not held while a space is compared.
fn find(state: &AppState, id: &str, folder: &Path) -> Result<bool> {
    let conn = rusqlite::Connection::open_with_flags(
        folder.join(crate::db::DATABASE_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let packs = super::updates::packs_read();
    let looked = findings(&conn, packs.as_deref(), &crate::time::today(&conn));
    drop(conn);
    let app = state.app();
    let mut changed = false;
    for (source, kind, found) in looked {
        let shelf = Shelf {
            source,
            space: id,
            kind,
        };
        changed |= news::set(&app, shelf, &found)?;
    }
    Ok(changed)
}

/// The spaces waiting to be read whole, and when each last was.
#[derive(Default)]
struct Finding {
    waiting: BTreeSet<String>,
    read: HashMap<String, Instant>,
    /// The day the playlists were held against: a season comes with the day.
    day: String,
}

impl Finding {
    /// Read whole the spaces that wait and were let be long enough. Whether
    /// what was found changed.
    fn step(&mut self, state: &AppState) -> bool {
        let today = crate::time::today(&state.app());
        let mut spaces: Vec<(String, std::path::PathBuf)> = others(state)
            .into_iter()
            .map(|space| (space.id, space.path.into()))
            .collect();
        spaces.push((state.space_id(), state.folder().path().to_path_buf()));
        if EVERY_SPACE.swap(false, Ordering::SeqCst) || self.day != today {
            self.day = today;
            self.read.clear();
            self.waiting = spaces.iter().map(|(id, _)| id.clone()).collect();
        }
        let mut changed = false;
        for (id, folder) in spaces {
            let rested = self
                .read
                .get(&id)
                .is_none_or(|read| read.elapsed() >= FIND_EVERY);
            if !rested || !self.waiting.remove(&id) {
                continue;
            }
            self.read.insert(id.clone(), Instant::now());
            match find(state, &id, &folder) {
                Ok(found) => changed |= found,
                Err(cause) => {
                    crate::log::warn("notices", &format!("a space could not be read: {cause}"));
                }
            }
        }
        changed
    }
}

/// Tell the window whenever the notices of any space change, whoever wrote
/// it: this window, an agent through `kilna --mcp`, a second copy. Until
/// v1.11 the bell asked every half minute and heard of a proposal late.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut known = Known::new();
        // What stands at the start the window asks for itself.
        let mut finding = Finding::default();
        look(
            app.state::<AppState>().inner(),
            &mut known,
            &mut finding.waiting,
        );
        loop {
            std::thread::sleep(LOOK_EVERY);
            let state = app.state::<AppState>();
            let told = look(state.inner(), &mut known, &mut finding.waiting);
            if finding.step(state.inner()) || told {
                changed(&app);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_from_another_process_is_heard_and_an_ordinary_one_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join(crate::db::DATABASE_FILE);
        crate::db::write_migrated(&database).unwrap();
        let state = AppState::open(&database).unwrap();
        let mut known = Known::new();
        let mut written = BTreeSet::new();
        assert!(!look(&state, &mut known, &mut written) || known.len() == 1);
        assert!(
            !look(&state, &mut known, &mut written),
            "nothing was written"
        );

        let outside = crate::db::open(&database).unwrap();
        let profile = crate::actions::active_profile_id(&outside).unwrap();
        journal::record(&outside, &profile, journal::Record::new("work.updated"));
        assert!(
            !look(&state, &mut known, &mut written),
            "an edit is not a notice"
        );

        journal::record(
            &outside,
            &profile,
            journal::Record::new("release.notReady").warn(),
        );
        assert!(look(&state, &mut known, &mut written), "a warning is");
        assert!(
            !look(&state, &mut known, &mut written),
            "and it is said once"
        );
    }

    #[test]
    fn what_a_space_is_found_to_need_is_kept_and_goes_when_it_is_put_right() {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join(crate::db::DATABASE_FILE);
        crate::db::write_migrated(&database).unwrap();
        let state = AppState::open(&database).unwrap();
        let outside = crate::db::open(&database).unwrap();
        outside
            .execute(
                "INSERT INTO playlist (id, profile_id, title, created_at, updated_at)
                 SELECT 'pl', id, 'Night Roads', '2026-01-05T10:00:00Z',
                        '2026-01-05T10:00:00Z' FROM profile LIMIT 1",
                [],
            )
            .unwrap();
        let shelf = Shelf {
            source: Source::Playlists,
            space: "here",
            kind: "check",
        };
        assert!(find(&state, "here", dir.path()).unwrap());
        let found = news::on(&state.app(), shelf).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].thing, "pl:empty");
        assert!(
            !find(&state, "here", dir.path()).unwrap(),
            "the same is not news twice"
        );

        outside
            .execute("UPDATE playlist SET aside = 1", [])
            .unwrap();
        assert!(find(&state, "here", dir.path()).unwrap());
        assert!(news::on(&state.app(), shelf).unwrap().is_empty());
    }
}
