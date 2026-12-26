use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::space::NewSpace;
use crate::state::AppState;

const BEFORE: &str = "2027-01-14T10:00:00.000Z";
const NOW: &str = "2027-02-20T12:00:00.000Z";

/// Three spaces a stable kilna worked in, copied before an alpha: `Harbour`,
/// opened last, `North coast`, and `Attic`, which the alpha never opened.
struct Machine {
    dir: tempfile::TempDir,
    harbour: Folder,
    north: Folder,
    attic: Folder,
}

/// The folder of such a machine, made once: a space takes seconds to make, and
/// every test wants three it can spoil.
static MADE: LazyLock<tempfile::TempDir> = LazyLock::new(|| {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::start(dir.path(), None).unwrap();
    for name in ["Attic", "North coast", "Harbour"] {
        let new = NewSpace {
            name: name.into(),
            kind: "novel".into(),
            colour: None,
            mark: None,
            type_id: None,
        };
        let made = crate::space::create(&state.app(), dir.path(), &new, None).unwrap();
        state.switch(&made.id).unwrap();
        note(&state.conn(), "before");
    }
    state
        .copy_every_space(BackupKind::BeforeAlpha, BEFORE)
        .unwrap();
    state.release();
    dir
});

fn machine() -> Machine {
    let dir = tempfile::tempdir().unwrap();
    backup::copy_dir(MADE.path(), dir.path()).unwrap();
    let list = db::open_app(&dir.path().join(db::APP_DATABASE_FILE)).unwrap();
    let folder = |name: &str| {
        let space = registry::by_name(&list, dir.path(), name).unwrap();
        Folder::new(space.path)
    };
    let (harbour, north, attic) = (folder("Harbour"), folder("North coast"), folder("Attic"));
    drop(list);
    note(
        &Connection::open(attic.database()).unwrap(),
        "after the copies",
    );
    Machine {
        dir,
        harbour,
        north,
        attic,
    }
}

fn note(conn: &Connection, body: &str) {
    conn.execute(
        "INSERT INTO note (id, profile_id, kind, body, created_at, updated_at)
         SELECT ?1 || (SELECT count(*) FROM note), id, 'note', ?1, ?2, ?2
         FROM profile WHERE is_active = 1",
        [body, BEFORE],
    )
    .unwrap();
}

fn notes(database: &Path) -> Vec<String> {
    let conn = Connection::open(database).unwrap();
    conn.prepare("SELECT body FROM note WHERE kind = 'note' ORDER BY rowid")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// What an alpha does to a database: gives it another shape and writes in it.
/// It is left as a kilna that was killed leaves one, with the last writes only
/// in the log.
fn opened_by_alpha(database: &Path, write: impl FnOnce(&Connection)) {
    let away = tempfile::tempdir().unwrap();
    let files = || {
        let [log, _] = backup::beside(database);
        [
            (database.to_path_buf(), away.path().join("db")),
            (log, away.path().join("log")),
        ]
    };
    {
        let conn = Connection::open(database).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        let found = migrations::current_version(&conn).unwrap();
        conn.pragma_update(None, "user_version", found + 5).unwrap();
        conn.execute_batch("CREATE TABLE of_the_alpha (id TEXT)")
            .unwrap();
        write(&conn);
        for (file, kept) in files() {
            std::fs::copy(file, kept).unwrap();
        }
    }
    for (file, kept) in files() {
        std::fs::copy(kept, file).unwrap();
    }
}

impl Machine {
    fn own(&self) -> PathBuf {
        self.dir.path().join(db::APP_DATABASE_FILE)
    }

    /// The alpha was here: all but the attic.
    fn moved_on(self) -> Self {
        let machine = self.moved_on_but_for_the_list();
        opened_by_alpha(&machine.own(), |_| {});
        machine
    }

    fn moved_on_but_for_the_list(self) -> Self {
        for folder in [&self.harbour, &self.north] {
            opened_by_alpha(&folder.database(), |conn| note(conn, "after"));
        }
        self
    }

    fn changed(&self) -> [PathBuf; 3] {
        [self.north.database(), self.harbour.database(), self.own()]
    }

    fn start(&self) -> Result<AppState> {
        AppState::start(self.dir.path(), None)
    }

    fn way(&self) -> WayBack {
        find(self.dir.path()).unwrap().way.unwrap()
    }

    /// What is beside the databases that was not there before.
    fn beside(&self) -> Vec<PathBuf> {
        self.changed()
            .iter()
            .flat_map(|database| std::fs::read_dir(database.parent().unwrap()).unwrap())
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                name.contains("replaced") || name.starts_with('.')
            })
            .collect()
    }

    fn is_as_the_alpha_left_it(&self) {
        for database in self.changed() {
            assert!(
                schema(&database).unwrap()
                    > if database == self.own() {
                        migrations::latest_app_version()
                    } else {
                        migrations::latest_version()
                    },
                "{}",
                database.display()
            );
        }
        for folder in [&self.harbour, &self.north] {
            assert_eq!(notes(&folder.database()), ["before", "after"]);
        }
    }
}

#[test]
fn a_stable_kilna_opens_the_copies_and_keeps_what_was_there() {
    let machine = machine().moved_on();
    assert!(matches!(machine.start(), Err(Error::SchemaTooNew { .. })));
    let found = find(machine.dir.path()).unwrap();
    assert_eq!(found.space.as_deref(), Some("Harbour"));
    let way = found.way.unwrap();
    assert_eq!(way.made_at, "2027-01-14T10:00:00Z");
    go(&way, NOW).unwrap();

    let state = machine.start().unwrap();
    assert_eq!(state.folder(), machine.harbour);
    assert_eq!(notes(&machine.harbour.database()), ["before"]);
    assert_eq!(notes(&machine.north.database()), ["before"]);
    assert_eq!(
        notes(&machine.attic.database()),
        ["before", "after the copies"],
        "a space this kilna can read keeps its rows"
    );

    // Today's, whole and with what was only in the log.
    let kept = |folder: &Folder| folder.path().join("kilna.replaced-2027-02-20T12-00-00.db");
    for folder in [&machine.harbour, &machine.north] {
        assert_eq!(notes(&kept(folder)), ["before", "after"]);
        assert_eq!(
            backup::kept(folder.path())
                .unwrap()
                .iter()
                .filter(|one| one.kind == BackupKind::BeforeAlpha)
                .count(),
            1
        );
    }
    assert!(!kept(&machine.attic).exists());
    let own = machine
        .dir
        .path()
        .join("app.replaced-2027-02-20T12-00-00.db");
    assert!(schema(&own).unwrap() > migrations::latest_app_version());
    assert_eq!(machine.beside().len(), 3, "and nothing is left lying");
}

/// Stopped by an error at any of the databases, everything is as it was, and
/// nothing hinders another try.
#[test]
fn a_failure_halfway_changes_nothing() {
    let machine = machine().moved_on();
    let way = machine.way();
    for at in 0..way.changes.len() {
        let count = AtomicUsize::new(0);
        let failed = go_by(&way, NOW, &|from, to| {
            if count.fetch_add(1, Ordering::SeqCst) == at {
                return Err(io::Error::other("the disk is gone"));
            }
            std::fs::rename(from, to)
        })
        .unwrap_err();
        let refusal = failed.refusal().unwrap();
        assert_eq!(refusal.code, "back.failed");
        assert_eq!(
            refusal.params["path"],
            way.changes[at].database.display().to_string()
        );
        machine.is_as_the_alpha_left_it();
        assert_eq!(machine.beside(), Vec::<PathBuf>::new());
    }
    go(&way, NOW).unwrap();
    machine.start().unwrap();
}

/// Ended in the middle, with nobody to put anything back: kilna still does not
/// start, and the same press goes on from where it was.
#[test]
fn what_was_cut_off_is_finished_by_the_next_try() {
    let all = |machine: Machine| machine.moved_on();
    let spaces = |machine: Machine| machine.moved_on_but_for_the_list();
    let cases: [(fn(Machine) -> Machine, usize, usize); 3] =
        [(all, 1, 2), (all, 2, 1), (spaces, 1, 1)];
    for (moved_on, at, left) in cases {
        let machine = moved_on(machine());
        let count = AtomicUsize::new(0);
        let cut = catch_unwind(AssertUnwindSafe(|| {
            go_by(&machine.way(), NOW, &|from, to| {
                assert!(count.fetch_add(1, Ordering::SeqCst) < at, "the power went");
                std::fs::rename(from, to)
            })
        }));
        assert!(cut.is_err());
        for database in machine.changed() {
            assert!(database.is_file(), "never missing: {}", database.display());
        }
        assert!(matches!(machine.start(), Err(Error::SchemaTooNew { .. })));
        let way = machine.way();
        assert_eq!(way.changes.len(), left);
        go(&way, "2027-02-20T12:05:00.000Z").unwrap();
        machine.start().unwrap();
        let after = machine
            .beside()
            .iter()
            .filter(|path| !path.to_string_lossy().contains("app.replaced"))
            .filter(|path| notes(path) == ["before", "after"])
            .count();
        assert!(after >= 2, "both spaces are kept as the alpha left them");
    }
}

#[test]
fn a_database_in_use_is_left_alone() {
    let machine = machine().moved_on();
    let other = Connection::open(machine.north.database()).unwrap();
    let reads: i64 = other
        .query_row("SELECT count(*) FROM note", [], |row| row.get(0))
        .unwrap();
    assert!(reads > 0);
    let refused = go(&machine.way(), NOW).unwrap_err();
    assert_eq!(refused.refusal().unwrap().code, "back.inUse");
    drop(other);
    machine.is_as_the_alpha_left_it();
    assert_eq!(machine.beside(), Vec::<PathBuf>::new());
}

#[test]
fn without_the_copy_of_what_opens_first_there_is_no_way_back() {
    let gone = |folder: &Path| std::fs::remove_dir_all(folder.join(backup::KEPT_DIR)).unwrap();

    let one = machine().moved_on();
    gone(one.north.path());
    let way = one.way();
    assert_eq!(way.changes.len(), 2, "another space stays as it is");
    go(&way, NOW).unwrap();
    one.start().unwrap();
    assert_eq!(notes(&one.north.database()), ["before", "after"]);

    let two = machine().moved_on();
    gone(two.harbour.path());
    let found = find(two.dir.path()).unwrap();
    assert_eq!(found.space.as_deref(), Some("Harbour"));
    assert!(found.way.is_none());

    // A copy this kilna cannot read either is no copy to it.
    let later = two.harbour.path().to_path_buf();
    let taken = |kind, at: &str| {
        backup::before_update(&later, &two.harbour.database(), kind, at).unwrap();
        find(two.dir.path()).unwrap().way
    };
    assert!(taken(BackupKind::BeforeAlpha, NOW).is_none());

    let three = machine().moved_on();
    gone(three.dir.path());
    let found = find(three.dir.path()).unwrap();
    assert!(found.space.is_none() && found.way.is_none());
}

/// The alpha may have changed a space and not the list of them.
#[test]
fn the_list_of_the_spaces_stays_when_this_kilna_can_read_it() {
    let machine = machine();
    opened_by_alpha(&machine.harbour.database(), |conn| note(conn, "after"));
    let way = machine.way();
    assert_eq!(way.changes.len(), 1);
    go(&way, NOW).unwrap();
    machine.start().unwrap();
    assert_eq!(notes(&machine.harbour.database()), ["before"]);
    assert_eq!(
        machine.beside(),
        [machine
            .harbour
            .path()
            .join("kilna.replaced-2027-02-20T12-00-00.db")]
    );
}
