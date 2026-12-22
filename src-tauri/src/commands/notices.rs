//! The bell: what asks to be looked at, across the spaces of this machine
//! (v1.11, ADR 0168).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::Result;
use crate::journal;
use crate::notices::{self, Notice, Place, Seen as SeenNotice, Source};
use crate::space::{self, Space};
use crate::state::AppState;

/// The event that says the notices are not what they were.
pub const EVENT: &str = "app:notices";

/// How often the databases are looked at. A look is two file stamps for each
/// space; a database is read only when its stamp moved.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// The spaces besides the open one that the bell gathers.
fn others(state: &AppState) -> Vec<Space> {
    space::others(&state.app(), state.app_dir(), &state.space_id())
        .into_iter()
        .filter(|space| space.trashed_at.is_none())
        .collect()
}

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
    let mut found = of_open(state.inner());
    for space in others(state.inner()) {
        found.extend(of_other(&space));
    }
    found.sort_by(|left, right| right.at.cmp(&left.at).then_with(|| left.id.cmp(&right.id)));
    notices::told(&state.app(), found)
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
    notices::quiet(&state.app(), source, quiet)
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
/// whether what they have to say changed.
fn look(state: &AppState, known: &mut Known) -> bool {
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

/// Tell the window whenever the notices of any space change, whoever wrote
/// it: this window, an agent through `kilna --mcp`, a second copy. Until
/// v1.11 the bell asked every half minute and heard of a proposal late.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut known = Known::new();
        // What stands at the start the window asks for itself.
        look(app.state::<AppState>().inner(), &mut known);
        loop {
            std::thread::sleep(LOOK_EVERY);
            if look(app.state::<AppState>().inner(), &mut known) {
                let _ = app.emit(EVENT, ());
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
        assert!(!look(&state, &mut known) || known.len() == 1);
        assert!(!look(&state, &mut known), "nothing was written");

        let outside = crate::db::open(&database).unwrap();
        let profile = crate::actions::active_profile_id(&outside).unwrap();
        journal::record(&outside, &profile, journal::Record::new("work.updated"));
        assert!(!look(&state, &mut known), "an edit is not a notice");

        journal::record(
            &outside,
            &profile,
            journal::Record::new("release.notReady").warn(),
        );
        assert!(look(&state, &mut known), "a warning is");
        assert!(!look(&state, &mut known), "and it is said once");
    }
}
