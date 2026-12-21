//! Looking after a space: how much room it takes, giving back what it no
//! longer uses, and an examination that says what is wrong with it (v0.114).
//!
//! All of it reads, except [`compact`], which rewrites the database file
//! smaller and changes no row. The examination repairs nothing: what it
//! finds is said, with names, and what to do about a lost file or a stray
//! one is the person's to decide - a doctor that deleted what it took for
//! litter would be one more way to lose a picture.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::exchange::backup;

/// How much room a space takes on disk, by what takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    /// The database file, with the write-ahead log beside it.
    pub database_bytes: u64,
    /// What compacting would give back: pages the database holds and no
    /// longer uses.
    pub reclaimable_bytes: u64,
    /// The files the space keeps, and how many.
    pub media_bytes: u64,
    pub media_files: usize,
    /// The copies kilna keeps of the database, and how many.
    pub backups_bytes: u64,
    pub backups: usize,
    /// The files set aside from `media/` (v0.220), and how many, and the
    /// folder they wait in.
    pub aside_bytes: u64,
    pub aside_files: usize,
    pub aside_folder: String,
}

fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

/// The database's own file and the log SQLite keeps beside it.
fn database_size(database: &Path) -> u64 {
    let mut log = database.as_os_str().to_owned();
    log.push("-wal");
    size_of(database) + size_of(Path::new(&log))
}

/// The folder in the space's `media/` the pictures of files only the cloud
/// holds are kept in: the cloud's, not files of the space's own.
const CLOUD_DIR: &str = "cloud";

/// The files of a folder at any depth, by their steps under it - `/`
/// between them - with their sizes: a thing's files lie in a folder of its
/// own since v0.258 (ADR 0153). What the cloud keeps (`cloud/`) is passed
/// over.
fn files_in(dir: &Path) -> Vec<(String, u64)> {
    fn walk(dir: &Path, steps: &str, found: &mut Vec<(String, u64)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let here = if steps.is_empty() {
                name.clone()
            } else {
                format!("{steps}/{name}")
            };
            match entry.file_type() {
                Ok(kind) if kind.is_file() => {
                    found.push((here, entry.metadata().map_or(0, |meta| meta.len())));
                }
                Ok(kind) if kind.is_dir() && !(steps.is_empty() && name == CLOUD_DIR) => {
                    walk(&entry.path(), &here, found);
                }
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, "", &mut found);
    found
}

/// A file's place under `dir`, from its steps as [`files_in`] says them.
fn at_steps(dir: &Path, steps: &str) -> PathBuf {
    steps
        .split('/')
        .fold(dir.to_path_buf(), |path, step| path.join(step))
}

/// Measure the space in `folder`, whose database is open on `conn`.
pub fn storage(conn: &Connection, folder: &Path, database: &Path, media: &Path) -> Result<Storage> {
    let free: i64 = conn.query_row("PRAGMA freelist_count", [], |row| row.get(0))?;
    let page: i64 = conn.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    let files = files_in(media);
    let kept = backup::kept(folder)?;
    let aside = set_aside_files(media);
    Ok(Storage {
        database_bytes: database_size(database),
        reclaimable_bytes: u64::try_from(free.saturating_mul(page)).unwrap_or(0),
        media_bytes: files.iter().map(|(_, bytes)| bytes).sum(),
        media_files: files.len(),
        backups_bytes: kept.iter().map(|one| one.bytes).sum(),
        backups: kept.len(),
        aside_bytes: aside.values().map(|(_, bytes)| bytes).sum(),
        aside_files: aside.len(),
        aside_folder: aside_root(media).display().to_string(),
    })
}

/// What compacting did to the database's size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Compacted {
    pub before_bytes: u64,
    pub after_bytes: u64,
}

/// Rewrite the database without the room it no longer uses.
///
/// A deleted row leaves its page to be used again rather than returning it,
/// so a space that lost a board of pictures' worth of rows keeps their size
/// until this is run. The log is folded in first and after, so the size read
/// is the size on disk.
pub fn compact(conn: &Connection, database: &Path) -> Result<Compacted> {
    let before_bytes = database_size(database);
    conn.execute_batch(
        "PRAGMA wal_checkpoint(TRUNCATE);
         VACUUM;
         PRAGMA wal_checkpoint(TRUNCATE);",
    )?;
    Ok(Compacted {
        before_bytes,
        after_bytes: database_size(database),
    })
}

/// How many names an examination lists of each thing it found; the count
/// says the rest.
const NAMED: usize = 20;

/// Some things of one kind an examination found: how many, and the first
/// of them by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub count: usize,
    pub names: Vec<String>,
}

impl Found {
    fn of(mut names: Vec<String>) -> Self {
        let count = names.len();
        names.truncate(NAMED);
        Self { count, names }
    }
}

/// A file a record names that is not on disk, and where to look for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LostFile {
    pub asset_id: String,
    pub name: String,
    /// The work it is a file of, when it is one's.
    pub work_id: Option<String>,
    pub work_title: Option<String>,
    /// Whether it is a copy kilna keeps in `media/`, which the person can
    /// hand back from wherever they have it. A file of a work's folder is
    /// looked for in the folder instead (v0.189).
    pub held: bool,
    /// Whether its bytes wait among the files set aside (v0.220).
    pub aside: bool,
}

/// The lost files: how many, the first of them, and how many of all of them
/// wait among the files set aside.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Lost {
    pub count: usize,
    pub files: Vec<LostFile>,
    pub aside: usize,
}

/// What an examination of a space found. Everything empty is a clean bill.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Examination {
    /// What SQLite says is wrong with the file itself, in its words.
    pub damage: Vec<String>,
    /// Rows that name a row that is not there.
    pub dangling: usize,
    /// Files attached to nothing: a row with no owner.
    pub ownerless: Found,
    /// Files a row names that are not on disk - the broken pictures.
    pub lost: Lost,
    /// Files in the space's folder that nothing names, not even the trash.
    pub stray: Found,
    pub stray_bytes: u64,
}

impl Examination {
    /// Whether anything at all was found.
    pub fn is_clean(&self) -> bool {
        self.damage.is_empty()
            && self.dangling == 0
            && self.ownerless.count == 0
            && self.lost.count == 0
            && self.stray.count == 0
    }
}

/// What a space's files say against its records: the part of an
/// examination a restore asks for (v0.220), without the reading of the
/// whole database file that the rest takes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesFound {
    pub ownerless: Vec<String>,
    pub lost: Vec<LostFile>,
    /// Files of `media/` nothing names, by name, with their size.
    pub stray: Vec<(String, u64)>,
}

/// The columns of `asset` that give a file its owner. A file with none of
/// them is attached to nothing; the tests hold this list to the schema.
const OWNERS: [&str; 6] = [
    "work_id",
    "release_id",
    "style_brick_id",
    "note_id",
    "canon_fact_id",
    "trial_id",
];

/// Examine the space open on `conn`, whose files are kept in `media`.
pub fn examine(conn: &Connection, media: &Path) -> Result<Examination> {
    let damage: Vec<String> = {
        let mut statement = conn.prepare(&format!("PRAGMA integrity_check({NAMED})"))?;
        statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter(|line| line != "ok")
            .collect()
    };
    let dangling = {
        let mut statement = conn.prepare("PRAGMA foreign_key_check")?;
        statement.query_map([], |_| Ok(()))?.count()
    };
    let files = look_at_files(conn, media)?;
    let lost_aside = files.lost.iter().filter(|file| file.aside).count();
    let stray_bytes = files.stray.iter().map(|(_, bytes)| bytes).sum();
    let mut lost = files.lost;
    let lost_count = lost.len();
    lost.truncate(NAMED);

    Ok(Examination {
        damage,
        dangling,
        ownerless: Found::of(files.ownerless),
        lost: Lost {
            count: lost_count,
            files: lost,
            aside: lost_aside,
        },
        stray: Found::of(files.stray.into_iter().map(|(name, _)| name).collect()),
        stray_bytes,
    })
}

/// The space's records against its files: those attached to nothing, those
/// whose file is gone, and the files of `media/` nothing names.
pub fn look_at_files(conn: &Connection, media: &Path) -> Result<FilesFound> {
    // What a row is called when it is said to a person: its label, the name
    // it arrived under, or the name it is stored as.
    let alone = OWNERS
        .iter()
        .map(|column| format!("a.{column} IS NULL"))
        .collect::<Vec<_>>()
        .join(" AND ");
    let mut statement = conn.prepare(&format!(
        "SELECT a.id, a.path, coalesce(nullif(a.label, ''), a.original_name, a.path),
                {alone}, a.work_id, w.title
           FROM asset a LEFT JOIN work w ON w.id = a.work_id
          ORDER BY a.created_at, a.rowid"
    ))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let aside = set_aside_files(media);
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut ownerless = Vec::new();
    let mut lost = Vec::new();
    for (asset_id, path, name, alone, work_id, work_title) in rows {
        if alone {
            ownerless.push(name.clone());
        }
        let stored = stored_name(media, &path);
        if !Path::new(&path).is_file() {
            let held = crate::folder::lies_under(Path::new(&path), media);
            lost.push(LostFile {
                asset_id,
                name,
                work_id,
                work_title,
                held,
                aside: held
                    && stored
                        .as_ref()
                        .is_some_and(|stored| aside.contains_key(stored)),
            });
        }
        named.extend(stored);
    }
    // What the trash keeps is named too: its files wait with their entries.
    let mut statement = conn.prepare(
        "SELECT json_extract(a.value, '$.path')
           FROM deletion, json_each(deletion.snapshot, '$.asset') AS a",
    )?;
    for path in statement
        .query_map(params![], |row| row.get::<_, Option<String>>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
    {
        named.extend(stored_name(media, &path));
    }

    let mut files = files_in(media);
    files.sort();
    let stray = files
        .into_iter()
        .filter(|(name, _)| !named.contains(name))
        .collect();

    Ok(FilesFound {
        ownerless,
        lost,
        stray,
    })
}

/// The folder beside a space's `media/` that files nothing names are set
/// aside in, a folder a time.
pub const ASIDE_DIR: &str = "set-aside";

fn aside_root(media: &Path) -> PathBuf {
    media.parent().unwrap_or(media).join(ASIDE_DIR)
}

/// The files set aside, by the name they are stored under, each with where
/// it waits and its size. Where two settings-aside hold one name - a file
/// set aside, put back and set aside again - the newer is the one.
fn set_aside_files(media: &Path) -> BTreeMap<String, (PathBuf, u64)> {
    let mut found = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(aside_root(media)) else {
        return found;
    };
    let mut times: Vec<PathBuf> = entries
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect();
    // Stamps sort as the moments they were made at; the newest goes last
    // and wins.
    times.sort();
    for time in times {
        for (name, bytes) in files_in(&time) {
            found.insert(name.clone(), (at_steps(&time, &name), bytes));
        }
    }
    found
}

/// A file nothing names that was written this recently may be one on its
/// way in - the bytes of a picture whose record is about to follow - and is
/// left where it is.
const ON_ITS_WAY: Duration = Duration::from_secs(60);

/// What setting the strays aside did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SetAside {
    pub count: usize,
    pub bytes: u64,
    /// The folder they went to; empty when none went.
    pub folder: String,
    /// Strays left where they were: written in the last minute, or one the
    /// system would not move.
    pub left: usize,
}

/// Move the files of `media/` that nothing names into a folder of their own
/// beside it (v0.220, 8039 p.1). Not deleted, and not the recycle bin: a
/// copy put back from before they came names them again, and the files
/// found there are what [`put_back`] returns to it (8039 p.2).
pub fn set_aside(conn: &Connection, media: &Path, now: SystemTime) -> Result<SetAside> {
    let strays = look_at_files(conn, media)?.stray;
    let folder = aside_root(media).join(backup::stamp(&crate::time::now()));
    let mut done = SetAside::default();
    for (name, bytes) in strays {
        let from = at_steps(media, &name);
        let recent = std::fs::metadata(&from)
            .and_then(|meta| meta.modified())
            .map_or(true, |written| {
                now.duration_since(written)
                    .map_or(true, |age| age < ON_ITS_WAY)
            });
        if recent {
            done.left += 1;
            continue;
        }
        std::fs::create_dir_all(&folder)?;
        if move_file(&from, &at_steps(&folder, &name)).is_err() {
            done.left += 1;
            continue;
        }
        // A thing's folder its last file left goes too.
        crate::asset::home::prune(media, &from);
        done.count += 1;
        done.bytes += bytes;
    }
    if done.count > 0 {
        done.folder = folder.display().to_string();
    }
    Ok(done)
}

/// Return to `media/` every file set aside that a record names again - a
/// copy put back from after it was set aside - and say how many.
pub fn put_back(conn: &Connection, media: &Path) -> Result<usize> {
    let aside = set_aside_files(media);
    let mut returned = 0;
    for lost in look_at_files(conn, media)?.lost {
        if !lost.aside {
            continue;
        }
        let Some(record) = crate::asset::get(conn, &lost.asset_id)? else {
            continue;
        };
        let to = Path::new(&record.path);
        // Two records of one file (a cloned video's): the first brought it.
        if to.is_file() {
            continue;
        }
        let Some((from, _)) = stored_name(media, &record.path).and_then(|name| aside.get(&name))
        else {
            continue;
        };
        move_file(from, to)?;
        returned += 1;
    }
    tidy_aside(media);
    Ok(returned)
}

/// Give a lost copy kilna kept its bytes again from a file the person has
/// (v0.220): copied in under the name the record keeps, so every record of
/// it sees it. Only a copy of `media/`, and only one of its own kind - a
/// picture is not handed back a clip.
pub fn hand_back(conn: &Connection, media: &Path, asset_id: &str, from: &Path) -> Result<()> {
    let record =
        crate::asset::get(conn, asset_id)?.ok_or_else(|| Error::not_found("asset", asset_id))?;
    let to = Path::new(&record.path);
    if to.is_file() {
        return Err(
            Error::refused("asset.notMissing").param("name", crate::asset::shown_name(&record))
        );
    }
    if !crate::folder::lies_under(to, media) {
        return Err(
            Error::refused("asset.notHeld").param("name", crate::asset::shown_name(&record))
        );
    }
    if !from.is_file() {
        return Err(Error::refused("asset.fileMissing").param("path", from.display().to_string()));
    }
    let ending = |path: &Path| {
        path.extension()
            .map(|ending| ending.to_string_lossy().to_lowercase())
    };
    if ending(from) != ending(to) {
        return Err(Error::refused("asset.otherKind")
            .param("name", crate::asset::shown_name(&record))
            .param("ending", ending(to).unwrap_or_default()));
    }
    // Written beside and then named: a copy cut short leaves no half a
    // picture under the record's name.
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(from, &part)?;
    std::fs::rename(&part, to)?;
    Ok(())
}

/// Move a file, across volumes too.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to)?;
    std::fs::remove_file(from)
}

/// Take away the folders of settings-aside left empty - a thing's folder
/// in one too - and the folder of them when none is left.
fn tidy_aside(media: &Path) {
    /// Whether `dir` was empty once its empty folders went, and so went too.
    fn emptied(dir: &Path) -> bool {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.filter_map(std::result::Result::ok) {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    emptied(&entry.path());
                }
            }
        }
        // Removes only an empty one.
        std::fs::remove_dir(dir).is_ok()
    }
    emptied(&aside_root(media));
}

/// The steps a path is stored under in `media/`, `/` between them; none for
/// a file kilna does not keep there.
///
/// Judged as [`crate::folder::lies_under`] judges: a drive letter in another
/// case, or the long-path prefix, is the same `media/`.
fn stored_name(media: &Path, path: &str) -> Option<String> {
    let path = Path::new(path);
    if !crate::folder::lies_under(path, media) {
        return None;
    }
    let skip = crate::folder::steps_of_path(media)?.len();
    let steps: Vec<String> = path
        .components()
        .filter(|step| matches!(step, Component::Prefix(_) | Component::Normal(_)))
        .skip(skip)
        .map(|step| step.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(steps.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::{self, NewAsset};
    use crate::fixtures;

    #[test]
    fn a_space_is_measured_by_what_takes_its_room() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let database = dir.path().join("kilna.db");
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let source = fixtures::file(dir.path(), "take.png");
        asset::attach(
            &conn,
            &profile_id,
            &media,
            &source,
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        backup::before_open(dir.path(), &database, "2026-11-01T08:00:00.000Z").unwrap();

        let measured = storage(&conn, dir.path(), &database, &media).unwrap();
        assert!(measured.database_bytes > 0);
        assert_eq!(measured.media_files, 1);
        assert_eq!(measured.media_bytes, size_of(&source));
        assert_eq!(measured.backups, 1);
        assert!(measured.backups_bytes > 0);
    }

    #[test]
    fn compacting_gives_back_what_deleted_rows_held() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let database = dir.path().join("kilna.db");
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let long = "a line of a song that is long enough to fill a page\n".repeat(400);
        for _ in 0..40 {
            fixtures::version(&conn, &song.id, "lyrics", &long);
        }
        conn.execute("DELETE FROM work_version", []).unwrap();
        let held = storage(&conn, dir.path(), &database, &media).unwrap();
        assert!(
            held.reclaimable_bytes > 0,
            "deleted rows left nothing to give back"
        );

        let compacted = compact(&conn, &database).unwrap();

        assert!(
            compacted.after_bytes < compacted.before_bytes,
            "{compacted:?}"
        );
        assert_eq!(
            storage(&conn, dir.path(), &database, &media)
                .unwrap()
                .reclaimable_bytes,
            0
        );
        // And the rows that were there are there.
        assert!(crate::work::get(&conn, &song.id).unwrap().is_some());
    }

    #[test]
    fn an_examination_names_lost_and_stray_files_and_touches_nothing() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        assert!(examine(&conn, &media).unwrap().is_clean());

        let attach = |name: &str| {
            asset::attach(
                &conn,
                &profile_id,
                &media,
                &fixtures::file(dir.path(), name),
                NewAsset {
                    work_id: Some(song.id.clone()),
                    ..NewAsset::default()
                },
            )
            .unwrap()
        };
        let kept = attach("kept.png");
        let lost = attach("lost.png");
        let trashed = attach("trashed.png");
        // One file gone from under its row, one file nothing names, and one
        // waiting in the trash - which is named, by its entry.
        std::fs::remove_file(&lost.path).unwrap();
        std::fs::write(media.join("stray.bin"), b"12345").unwrap();
        crate::actions::asset::detach(&conn, &trashed.id).unwrap();

        let found = examine(&conn, &media).unwrap();

        assert!(found.damage.is_empty(), "{:?}", found.damage);
        assert_eq!(found.dangling, 0);
        assert_eq!(found.lost.count, 1);
        assert_eq!(
            found.lost.files,
            [LostFile {
                asset_id: lost.id.clone(),
                name: "lost.png".into(),
                work_id: Some(song.id.clone()),
                work_title: Some("Harbour lights".into()),
                held: true,
                aside: false,
            }]
        );
        assert_eq!(found.stray, Found::of(vec!["stray.bin".into()]));
        assert_eq!(found.stray_bytes, 5);
        assert_eq!(found.ownerless.count, 0);
        // It only looked: the stray file and the kept one are where they were.
        assert!(media.join("stray.bin").is_file());
        assert!(Path::new(&kept.path).is_file());
        assert!(Path::new(&trashed.path).is_file());
    }

    /// A stray old enough, set aside with every other, as an examination
    /// would see the space a minute on.
    fn a_minute_on() -> SystemTime {
        SystemTime::now() + Duration::from_secs(120)
    }

    /// Strays go to a folder beside `media/` - not deleted - and one written
    /// in the last minute, which may be on its way in, stays (v0.220).
    #[test]
    fn strays_are_set_aside_beside_the_space_and_one_on_its_way_stays() {
        let (conn, _, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        std::fs::write(media.join("old.bin"), b"12345").unwrap();
        std::fs::write(media.join("new.bin"), b"123").unwrap();
        let fresh = std::fs::File::options()
            .write(true)
            .open(media.join("new.bin"))
            .unwrap();
        fresh
            .set_modified(a_minute_on() - Duration::from_secs(10))
            .unwrap();
        drop(fresh);

        let done = set_aside(&conn, &media, a_minute_on()).unwrap();

        assert_eq!((done.count, done.bytes, done.left), (1, 5, 1));
        let folder = PathBuf::from(&done.folder);
        // By the real paths: on macOS the temporary directory is reached
        // through a link (/var is /private/var), and the database names it
        // by where it really is.
        let beside = std::fs::canonicalize(dir.path().join(ASIDE_DIR)).unwrap();
        assert!(
            std::fs::canonicalize(&folder).unwrap().starts_with(&beside),
            "{folder:?}"
        );
        assert!(folder.join("old.bin").is_file());
        assert!(!media.join("old.bin").exists());
        assert!(media.join("new.bin").is_file(), "the one on its way stays");
        assert_eq!(
            examine(&conn, &media).unwrap().stray,
            Found::of(vec!["new.bin".into()])
        );

        let database = dir.path().join("kilna.db");
        let measured = storage(&conn, dir.path(), &database, &media).unwrap();
        assert_eq!((measured.aside_files, measured.aside_bytes), (1, 5));
        assert_eq!(measured.media_files, 1);
    }

    /// A copy put back from before a file came leaves it a stray; set aside,
    /// and the later copy put back again, the record names it once more and
    /// the file goes home (v0.220, 8039 p.2).
    #[test]
    fn a_file_set_aside_goes_back_when_a_record_names_it_again() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let later = asset::attach(
            &conn,
            &profile_id,
            &media,
            &fixtures::file(dir.path(), "later.png"),
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        // The older copy put back: its database never had the record.
        let row: String = conn
            .query_row(
                "SELECT json_object('id', id, 'profile_id', profile_id, 'work_id', work_id,
                        'kind', kind, 'path', path, 'original_name', original_name,
                        'created_at', created_at)
                   FROM asset WHERE id = ?1",
                params![later.id],
                |row| row.get(0),
            )
            .unwrap();
        conn.execute("DELETE FROM asset WHERE id = ?1", params![later.id])
            .unwrap();
        // A picture the cloud keeps is the cloud's, never a stray.
        std::fs::create_dir_all(media.join("cloud")).unwrap();
        std::fs::write(media.join("cloud").join("0a1b.jpg"), b"the cloud's").unwrap();
        assert_eq!(examine(&conn, &media).unwrap().stray.count, 1);
        set_aside(&conn, &media, a_minute_on()).unwrap();
        assert!(examine(&conn, &media).unwrap().is_clean());
        assert!(
            !media.join("works").exists(),
            "the thing's folder it left empty went with it (v0.258)"
        );

        // The later copy put back: the record is there again, its file not.
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, original_name, created_at)
             SELECT j->>'id', j->>'profile_id', j->>'work_id', j->>'kind', j->>'path',
                    j->>'original_name', j->>'created_at'
               FROM (SELECT ?1 AS j)",
            params![row],
        )
        .unwrap();
        let found = examine(&conn, &media).unwrap();
        assert_eq!((found.lost.count, found.lost.aside), (1, 1));
        assert!(found.lost.files[0].aside);

        assert_eq!(put_back(&conn, &media).unwrap(), 1);
        assert!(
            Path::new(&later.path).is_file(),
            "back in its thing's folder"
        );
        assert!(examine(&conn, &media).unwrap().is_clean());
        assert!(
            !dir.path().join(ASIDE_DIR).exists(),
            "an emptied setting-aside leaves no folder"
        );
    }

    /// A lost copy kilna kept is handed back from a file the person has: of
    /// its own kind only, and only while it is lost (v0.220).
    #[test]
    fn a_lost_copy_is_handed_back_from_a_file_of_its_kind() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let picture = asset::attach(
            &conn,
            &profile_id,
            &media,
            &fixtures::file(dir.path(), "cover.png"),
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let here = dir.path().join("cover.png");
        assert!(
            hand_back(&conn, &media, &picture.id, &here).is_err(),
            "nothing to hand back while it is there"
        );
        std::fs::remove_file(&picture.path).unwrap();

        let clip = fixtures::file(dir.path(), "take.mp4");
        assert!(hand_back(&conn, &media, &picture.id, &clip).is_err());
        // The ending is the kind whatever its case.
        std::fs::create_dir(dir.path().join("found")).unwrap();
        let shouting = dir.path().join("found").join("COVER.PNG");
        std::fs::copy(&here, &shouting).unwrap();
        hand_back(&conn, &media, &picture.id, &shouting).unwrap();

        assert_eq!(
            std::fs::read(&picture.path).unwrap(),
            std::fs::read(&here).unwrap()
        );
        assert!(examine(&conn, &media).unwrap().is_clean());
        assert!(here.is_file(), "the person's own file stays theirs");
    }

    /// A file of a work's folder is not a copy kilna holds: it is found in
    /// the folder, not handed back here.
    #[test]
    fn a_file_of_a_works_folder_is_not_handed_back() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let outside = dir.path().join("folder").join("take.wav");
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
             VALUES ('a-out', ?1, ?2, 'audio', ?3, '2026-01-01T09:00:00.000Z')",
            params![profile_id, song.id, outside.display().to_string()],
        )
        .unwrap();

        let found = examine(&conn, &media).unwrap();
        assert!(!found.lost.files[0].held);
        let take = fixtures::file(dir.path(), "take.wav");
        assert!(hand_back(&conn, &media, "a-out", &take).is_err());
        assert!(!outside.exists());
    }

    /// Every column that gives a file an owner is one the examination asks:
    /// a canon card's picture was said to be attached to nothing until
    /// v0.220, its column missing from the list.
    #[test]
    fn every_owner_of_a_file_is_asked() {
        let (conn, _, _dir) = fixtures::workspace_on_disk();
        let mut statement = conn
            .prepare("SELECT name FROM pragma_table_info('asset')")
            .unwrap();
        let mut owners: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<String>>>()
            .unwrap()
            .into_iter()
            .filter(|name| name.ends_with("_id") && name != "profile_id")
            .collect();
        owners.sort();
        let mut asked: Vec<String> = OWNERS.iter().map(ToString::to_string).collect();
        asked.sort();
        assert_eq!(owners, asked);
    }
}
