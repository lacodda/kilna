//! A space's own copies in its cloud (v0.222, ADR 0123, tasks 3277-3280).

use std::path::Path;
use std::sync::atomic::AtomicBool;

use rusqlite::Connection;

use super::{FOLDER, FolderCloud};
use crate::cloud::Cloud;
use crate::cloud::carry::Following;
use crate::cloud::copies::{self, CLOUD_KEEPS_AT_LEAST, Sent};
use crate::error::{Error, Result};
use crate::exchange::backup::{self, KEPT_DIR};
use crate::fixtures;
use crate::plugin::Run;
use crate::plugin::storage::Entry;

const AT: &str = "2026-11-20T09:00:00.000Z";

fn day(n: u32) -> String {
    format!("2026-11-{n:02}T08:00:00.000Z")
}

/// Call the cloud quietly: nothing stops it, nothing is told.
fn quietly<T>(go: impl FnOnce(&mut Following<'_>) -> T) -> T {
    let cancel = AtomicBool::new(false);
    let mut nothing = |_: crate::plugin::Progress| {};
    let mut following = Following {
        cancel: &cancel,
        on_progress: &mut nothing,
    };
    go(&mut following)
}

/// A space on the disk with a work in it, and the copies kilna took of it
/// on the days given, oldest first.
struct Space {
    _conn: Connection,
    dir: tempfile::TempDir,
}

fn space(days: &[u32]) -> Space {
    let (conn, profile_id, dir) = fixtures::workspace_on_disk();
    fixtures::song(&conn, &profile_id, "Harbour lights");
    let database = dir.path().join("kilna.db");
    for n in days {
        backup::before_open(dir.path(), &database, &day(*n))
            .unwrap()
            .unwrap();
    }
    Space { _conn: conn, dir }
}

impl Space {
    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn names(&self) -> Vec<String> {
        backup::kept(self.path())
            .unwrap()
            .into_iter()
            .map(|copy| copy.name)
            .collect()
    }

    fn send_all(&self, cloud: &dyn Cloud) -> Vec<Sent> {
        copies::unsent(self.path())
            .unwrap()
            .iter()
            .map(|copy| {
                quietly(|following| {
                    copies::send(cloud, self.path(), FOLDER, copy, following, AT).unwrap()
                })
            })
            .collect()
    }
}

/// What a squeezed copy in the cloud holds, unsqueezed.
fn unsqueezed(cloud: &FolderCloud, remote: &str) -> Vec<u8> {
    zstd::stream::decode_all(std::fs::File::open(cloud.at(remote)).unwrap()).unwrap()
}

fn titles(database: &Path) -> Vec<String> {
    let conn = Connection::open(database).unwrap();
    let mut statement = conn.prepare("SELECT title FROM work").unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<String>>>()
        .unwrap()
}

/// A cloud that turns every call away, as a plugin with no session does.
struct Refusing;

impl Cloud for Refusing {
    fn put(&self, _: &Path, _: &str, _: u64, _: Run<'_>) -> Result<Entry> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
    fn get(&self, _: &str, _: &Path, _: u64, _: Run<'_>) -> Result<()> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
    fn list(&self, _: &str, _: Run<'_>) -> Result<Vec<Entry>> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
    fn stat(&self, _: &str, _: Run<'_>) -> Result<Option<Entry>> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
    fn remove(&self, _: &str, _: Run<'_>) -> Result<()> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
    fn move_file(&self, _: &str, _: &str, _: u64, _: Run<'_>) -> Result<Entry> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
    fn prune(&self, _: &str, _: &str, _: Run<'_>) -> Result<usize> {
        Err(Error::refused("plugin.reported").param("message", "not logged in"))
    }
}

#[test]
fn a_new_copy_goes_up_squeezed_into_the_spaces_own_corner() {
    let space = space(&[1]);
    let cloud = FolderCloud::new();
    let copy = backup::kept(space.path()).unwrap().remove(0);

    let sent = quietly(|following| {
        copies::send(&cloud, space.path(), FOLDER, &copy, following, AT).unwrap()
    });

    assert_eq!(
        sent.remote,
        format!("{FOLDER}/.kilna/backups/daily-2026-11-01T08-00-00.db.zst")
    );
    assert!(
        sent.remote_bytes < copy.bytes / 2,
        "{} squeezed to {}",
        copy.bytes,
        sent.remote_bytes
    );
    assert_eq!(
        unsqueezed(&cloud, &sent.remote),
        std::fs::read(&copy.path).unwrap(),
        "the cloud's copy is the copy"
    );
    // Written down beside the copies, and nothing of the work left behind.
    assert_eq!(copies::sent(space.path()), std::slice::from_ref(&sent));
    assert!(copies::unsent(space.path()).unwrap().is_empty());
    let work = space.path().join(KEPT_DIR).join(".cloud");
    assert_eq!(std::fs::read_dir(work).unwrap().count(), 0);
    assert_eq!(space.names(), ["daily-2026-11-01T08-00-00.db"]);
}

#[test]
fn a_copy_the_cloud_holds_already_is_not_sent_again() {
    let space = space(&[1]);
    let cloud = FolderCloud::new();
    space.send_all(&cloud);
    assert_eq!(cloud.sent.get(), 1);

    // What went up forgotten - the file beside the copies lost - and asked
    // again: the cloud holds it at the size it would have.
    std::fs::remove_file(space.path().join(KEPT_DIR).join("cloud.json")).unwrap();
    assert_eq!(copies::unsent(space.path()).unwrap().len(), 1);
    space.send_all(&cloud);
    assert_eq!(cloud.sent.get(), 1, "sent twice");
    assert!(copies::unsent(space.path()).unwrap().is_empty());
}

#[test]
fn a_plugin_that_refuses_lets_no_copy_leave_the_disk() {
    let space = space(&[1, 2, 3, 4]);
    let copy = backup::kept(space.path()).unwrap().remove(0);

    let refused =
        quietly(|following| copies::send(&Refusing, space.path(), FOLDER, &copy, following, AT));
    assert!(refused.is_err());
    // A client that says it sent what never went is caught by the reading
    // after it.
    let lying = FolderCloud {
        lies: true,
        ..FolderCloud::new()
    };
    let lied =
        quietly(|following| copies::send(&lying, space.path(), FOLDER, &copy, following, AT));
    assert_eq!(lied.unwrap_err().reason().key, "refusal.cloud.notThere");

    let gone = quietly(|following| copies::trim(&Refusing, space.path(), 1, following)).unwrap();
    assert!(gone.is_empty());
    let gone = quietly(|following| copies::trim(&lying, space.path(), 1, following)).unwrap();
    assert!(gone.is_empty());
    assert_eq!(space.names().len(), 4, "a copy left the disk unsent");
    assert!(copies::sent(space.path()).is_empty());
}

#[test]
fn the_disk_keeps_the_newest_and_the_rest_go_once_the_cloud_shows_them_whole() {
    let space = space(&[1, 2, 3, 4]);
    let cloud = FolderCloud::new();
    // A log beside the oldest, which goes with it.
    let oldest = space
        .path()
        .join(KEPT_DIR)
        .join("daily-2026-11-01T08-00-00.db");
    let mut wal = oldest.clone().into_os_string();
    wal.push("-wal");
    let sent = space.send_all(&cloud);
    std::fs::write(&wal, b"").unwrap();
    // The cloud's copy of the second day is not whole any more.
    let second = sent.iter().find(|one| one.name.contains("11-02")).unwrap();
    std::fs::write(cloud.at(&second.remote), b"half").unwrap();

    let gone = quietly(|following| copies::trim(&cloud, space.path(), 2, following)).unwrap();

    assert_eq!(gone, ["daily-2026-11-01T08-00-00.db"]);
    assert!(!Path::new(&wal).exists(), "the log was left behind");
    assert_eq!(
        space.names(),
        [
            "daily-2026-11-04T08-00-00.db",
            "daily-2026-11-03T08-00-00.db",
            "daily-2026-11-02T08-00-00.db",
        ],
        "the newest two, and the one the cloud does not hold whole"
    );
}

#[test]
fn the_cloud_lets_go_of_copies_kept_too_long_but_never_the_newest_few() {
    let space = space(&[1, 2, 3, 4, 5]);
    let cloud = FolderCloud::new();
    space.send_all(&cloud);
    let there = |cloud: &FolderCloud| {
        quietly(|following| copies::listed(cloud, space.path(), FOLDER, following)).unwrap()
    };

    // Every one is older than a day on the 20th: all but the newest three
    // go.
    let kept_forever =
        quietly(|following| copies::prune(&cloud, space.path(), FOLDER, 0, AT, following)).unwrap();
    assert!(kept_forever.is_empty(), "days 0 keeps every copy");
    let gone =
        quietly(|following| copies::prune(&cloud, space.path(), FOLDER, 1, AT, following)).unwrap();
    assert_eq!(gone.len(), 2);
    let left = there(&cloud);
    assert_eq!(left.len(), CLOUD_KEEPS_AT_LEAST);
    assert_eq!(left[0].name, "daily-2026-11-05T08-00-00.db");
    assert_eq!(copies::sent(space.path()).len(), CLOUD_KEEPS_AT_LEAST);

    // A month keeps them all.
    let space = self::space(&[1, 2, 3, 4, 5]);
    let cloud = FolderCloud::new();
    space.send_all(&cloud);
    let gone = quietly(|following| copies::prune(&cloud, space.path(), FOLDER, 30, AT, following))
        .unwrap();
    assert!(gone.is_empty());
}

#[test]
fn a_copy_only_the_cloud_holds_comes_back_whole_and_known_again() {
    let space = space(&[1, 2]);
    let cloud = FolderCloud::new();
    space.send_all(&cloud);
    let original = std::fs::read(
        space
            .path()
            .join(KEPT_DIR)
            .join("daily-2026-11-01T08-00-00.db"),
    )
    .unwrap();
    quietly(|following| copies::trim(&cloud, space.path(), 1, following)).unwrap();
    assert_eq!(space.names(), ["daily-2026-11-02T08-00-00.db"]);

    // The file beside the copies lost: the cloud's listing knows them again.
    std::fs::remove_file(space.path().join(KEPT_DIR).join("cloud.json")).unwrap();
    let listed =
        quietly(|following| copies::listed(&cloud, space.path(), FOLDER, following)).unwrap();
    assert_eq!(listed.len(), 2);
    copies::reconcile(space.path(), &listed, AT).unwrap();
    let there = copies::sent(space.path())
        .into_iter()
        .find(|one| one.name == "daily-2026-11-01T08-00-00.db")
        .unwrap();
    assert_eq!(there.made_at, "2026-11-01T08:00:00Z");

    let brought =
        quietly(|following| copies::fetch(&cloud, space.path(), &there, following)).unwrap();
    assert_eq!(std::fs::read(&brought).unwrap(), original);
    assert_eq!(titles(&brought), ["Harbour lights"]);
    backup::check(&brought).unwrap();
    assert_eq!(
        space.names(),
        [
            "daily-2026-11-02T08-00-00.db",
            "daily-2026-11-01T08-00-00.db",
        ]
    );
}

#[test]
fn a_copy_of_the_folder_taken_with_the_space_open_goes_up_whole() {
    let space = space(&[]);
    // A copy of the folder with the space open: what was written last is
    // still in the log beside the database.
    let folder = space.path().join(KEPT_DIR).join("before-a-script");
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["kilna.db", "kilna.db-wal", "kilna.db-shm"] {
        let from = space.path().join(name);
        if from.is_file() {
            std::fs::copy(&from, folder.join(name)).unwrap();
        }
    }
    let held = |folder: &Path| {
        let mut names: Vec<(String, u64)> = std::fs::read_dir(folder)
            .unwrap()
            .map(|one| one.unwrap())
            .map(|one| {
                (
                    one.file_name().to_string_lossy().into_owned(),
                    one.metadata().unwrap().len(),
                )
            })
            .collect();
        names.sort();
        names
    };
    let before = held(&folder);
    assert!(
        backup::kept(space.path()).unwrap()[0].logs_writes(),
        "the rehearsal needs a log with writes in it: {before:?}"
    );
    let cloud = FolderCloud::new();
    let sent = space.send_all(&cloud);

    assert_eq!(sent.len(), 1);
    assert_eq!(held(&folder), before, "the copy was opened in place");
    let copied = backup::kept(space.path()).unwrap().remove(0);
    // In the cloud by the moment of its file, as kilna names a copy taken
    // outside it.
    let stamp = copied.made_at.replace(':', "-");
    let stamp = stamp.trim_end_matches('Z');
    assert!(
        sent[0]
            .remote
            .ends_with(&format!("/.kilna/backups/outside-{stamp}.db.zst")),
        "{}",
        sent[0].remote
    );
    let whole = tempfile::tempdir().unwrap();
    let database = whole.path().join("kilna.db");
    std::fs::write(&database, unsqueezed(&cloud, &sent[0].remote)).unwrap();
    assert_eq!(titles(&database), ["Harbour lights"]);

    // What went up lost: the cloud's list alone dates it.
    std::fs::remove_file(space.path().join(KEPT_DIR).join("cloud.json")).unwrap();
    let listed =
        quietly(|following| copies::listed(&cloud, space.path(), FOLDER, following)).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].kind, backup::BackupKind::Outside);
    assert_eq!(listed[0].made_at, copied.made_at);
}

/// Found live (v0.222): the window read the cloud's list while the runner
/// wrote a copy down, and the list's write undid the runner's - the copy
/// went up again, and was listed twice.
#[test]
fn a_list_read_while_copies_go_up_forgets_none_of_them() {
    let space = space(&[1]);
    let folder = space.path().join(KEPT_DIR).join("before-a-script");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(space.path().join("kilna.db"), folder.join("kilna.db")).unwrap();
    let cloud = FolderCloud::new();
    let all = backup::kept(space.path()).unwrap();
    let outside = all.iter().find(|one| one.folder).unwrap();
    let daily = all.iter().find(|one| !one.folder).unwrap();

    // The folder's copy goes up; the list is read, and taken without the
    // record - as a list read before the runner wrote it down is.
    quietly(|following| copies::send(&cloud, space.path(), FOLDER, outside, following, AT))
        .unwrap();
    let written = std::fs::read(space.path().join(KEPT_DIR).join("cloud.json")).unwrap();
    std::fs::remove_file(space.path().join(KEPT_DIR).join("cloud.json")).unwrap();
    let asked_at = "2026-11-20T09:00:01.000Z";
    let stale =
        quietly(|following| copies::listed(&cloud, space.path(), FOLDER, following)).unwrap();
    assert!(stale[0].name.starts_with("outside-"), "{stale:?}");
    // The runner's record lands, and the next copy goes up after the list.
    std::fs::write(space.path().join(KEPT_DIR).join("cloud.json"), written).unwrap();
    quietly(|following| {
        copies::send(
            &cloud,
            space.path(),
            FOLDER,
            daily,
            following,
            "2026-11-20T09:00:05.000Z",
        )
    })
    .unwrap();

    copies::reconcile(space.path(), &stale, asked_at).unwrap();

    let known = copies::sent(space.path());
    let mut names: Vec<&str> = known.iter().map(|one| one.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["before-a-script", "daily-2026-11-01T08-00-00.db"]);
    assert!(copies::unsent(space.path()).unwrap().is_empty());
    assert_eq!(cloud.sent.get(), 2, "a copy went up twice");

    // A record by the cloud's name alone gives way to the copy's own.
    std::fs::remove_file(space.path().join(KEPT_DIR).join("cloud.json")).unwrap();
    copies::reconcile(space.path(), &stale, asked_at).unwrap();
    for copy in copies::unsent(space.path()).unwrap() {
        quietly(|following| copies::send(&cloud, space.path(), FOLDER, &copy, following, AT))
            .unwrap();
    }
    let known = copies::sent(space.path());
    assert_eq!(known.len(), 2, "{known:?}");
    assert!(known.iter().any(|one| one.name == "before-a-script"));
    assert_eq!(cloud.sent.get(), 2, "the cloud held them already");
}

/// Found live (v0.222): a copy read by SQLite gets an index and an empty
/// log beside it, and was taken for another copy - sent again, or failed
/// as changed while it went up. A reading leaves it the copy it was.
#[test]
fn a_copy_read_since_it_went_up_is_the_copy_that_went() {
    let space = space(&[1]);
    let cloud = FolderCloud::new();
    space.send_all(&cloud);
    let copy = backup::kept(space.path()).unwrap().remove(0);
    backup::check(Path::new(&copy.path)).unwrap();
    assert!(
        backup::kept(space.path()).unwrap()[0].has_log(),
        "the reading left nothing"
    );

    assert!(copies::unsent(space.path()).unwrap().is_empty());
    let gone = quietly(|following| copies::trim(&cloud, space.path(), 0, following)).unwrap();
    assert_eq!(gone, [copy.name]);
    assert_eq!(
        std::fs::read_dir(space.path().join(KEPT_DIR))
            .unwrap()
            .count(),
        2,
        "cloud.json and .cloud"
    );
}

/// A copy brought back from the cloud lands without the files its check
/// left, and is known as the copy in the cloud.
#[test]
fn a_copy_brought_back_lands_clean_and_known() {
    let space = space(&[1, 2]);
    let cloud = FolderCloud::new();
    space.send_all(&cloud);
    quietly(|following| copies::trim(&cloud, space.path(), 1, following)).unwrap();
    let there = copies::sent(space.path())
        .into_iter()
        .find(|one| one.name == "daily-2026-11-01T08-00-00.db")
        .unwrap();

    let brought =
        quietly(|following| copies::fetch(&cloud, space.path(), &there, following)).unwrap();

    let mut beside = brought.clone().into_os_string();
    beside.push("-shm");
    assert!(!Path::new(&beside).exists(), "the check's index came along");
    assert!(
        copies::unsent(space.path()).unwrap().is_empty(),
        "taken for another copy"
    );
    let work = space.path().join(KEPT_DIR).join(".cloud");
    assert_eq!(std::fs::read_dir(work).unwrap().count(), 0);
}

#[test]
fn taking_stock_passes_over_the_spaces_own_corner() {
    assert!(copies::is_own(
        ".kilna/backups/daily-2026-11-01T08-00-00.db.zst"
    ));
    assert!(copies::is_own(".KILNA"));
    assert!(!copies::is_own("songs/.kilna-notes.txt"));
    assert!(!copies::is_own("kilna/raw.wav"));
}
