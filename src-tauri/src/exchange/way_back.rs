//! The way back from an early build (ADR 0309): every database a newer kilna
//! gave another shape goes aside, and the copy taken before it comes in its
//! place.
//!
//! Each is replaced by one rename over it, with today's kept under another name
//! before that. Whatever stops it - an error, the power - finds a database as
//! it was or as the copy has it, and never none: a kilna that finds no list of
//! spaces makes a new one.

use std::io;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::backup::{self, BackupKind, KeptBackup};
use crate::db::{self, migrations};
use crate::error::{Error, Result};
use crate::space::lock::{self, Hold};
use crate::space::{Folder, registry};

/// What the copies would be put in place of, in the order it is done.
#[derive(Debug, Clone)]
pub struct WayBack {
    changes: Vec<Change>,
    /// When the copy that would open was taken.
    pub made_at: String,
}

#[derive(Debug, Clone)]
struct Change {
    database: PathBuf,
    copy: PathBuf,
    /// The space's folder; none for the application's own database.
    space: Option<Folder>,
}

/// What a kilna that cannot start on its data can say of them.
#[derive(Debug, Default)]
pub struct Found {
    /// The space it was to open, by its name.
    pub space: Option<String>,
    pub way: Option<WayBack>,
}

/// Look for what was to be opened in `app_dir`, and for the copies to go back
/// to. There is no way back without a copy of what opens first: the list of the
/// spaces, and the space opened last. Another space without one stays as it is.
pub fn find(app_dir: &Path) -> Result<Found> {
    let own = app_dir.join(db::APP_DATABASE_FILE);
    let latest = migrations::latest_app_version();
    let copy = if schema(&own)? > latest {
        let Some(copy) = copy_before(app_dir, latest)? else {
            return Ok(Found::default());
        };
        Some(copy)
    } else {
        None
    };
    let listed = {
        // Read in memory, at the shape this kilna knows: the copy stays as it
        // was taken.
        let from = copy
            .as_ref()
            .map_or(own.as_path(), |copy| Path::new(&copy.path));
        let mut list = Connection::open_in_memory()?;
        list.restore("main", from, None::<fn(rusqlite::backup::Progress)>)?;
        migrations::apply_app(&mut list)?;
        registry::list(&list, app_dir, None)?
    };
    let first = listed
        .iter()
        .find(|space| space.trashed_at.is_none() && space.reachable);
    let space = first.map(|space| space.name.clone());

    let mut changes = Vec::new();
    let mut opens = None;
    for one in listed.iter().filter(|space| space.reachable) {
        let folder = Folder::new(&one.path);
        let database = folder.database();
        if schema(&database)? <= migrations::latest_version() {
            continue;
        }
        let is_first = first.is_some_and(|first| first.id == one.id);
        match copy_before(folder.path(), migrations::latest_version())? {
            Some(copy) => {
                let change = Change {
                    database,
                    copy: copy.path.into(),
                    space: Some(folder),
                };
                if is_first {
                    opens = Some((change, copy.made_at));
                } else {
                    changes.push(change);
                }
            }
            None if is_first => return Ok(Found { space, way: None }),
            None => crate::log::warn("back", &format!("no copy to go back to of {}", one.path)),
        }
    }
    // Last the one that opens first, and the list of them all after it: until
    // they are back kilna does not start, and what was left is done then.
    let mut made_at = None;
    if let Some((change, at)) = opens {
        changes.push(change);
        made_at = Some(at);
    }
    if let Some(copy) = copy {
        changes.push(Change {
            database: own,
            copy: copy.path.into(),
            space: None,
        });
        made_at = made_at.or(Some(copy.made_at));
    }
    Ok(Found {
        space,
        way: made_at.map(|made_at| WayBack { changes, made_at }),
    })
}

/// The shape a database has, read through a connection that changes nothing.
fn schema(database: &Path) -> Result<i64> {
    let conn = Connection::open_with_flags(
        database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )?;
    migrations::current_version(&conn)
}

/// The newest copy in `folder` taken before an early build that a kilna knowing
/// no shape after `latest` can read.
fn copy_before(folder: &Path, latest: i64) -> Result<Option<KeptBackup>> {
    Ok(backup::kept(folder)?.into_iter().find(|copy| {
        copy.kind == BackupKind::BeforeAlpha
            && schema(Path::new(&copy.path)).is_ok_and(|found| (1..=latest).contains(&found))
    }))
}

/// Put the copies in place, and keep today's databases beside them. Said to
/// have failed, it changed nothing.
pub fn go(way: &WayBack, now: &str) -> Result<()> {
    go_by(way, now, &|from, to| std::fs::rename(from, to))
}

/// [`go`], with the move of a file handed in.
fn go_by(way: &WayBack, now: &str, put: &dyn Fn(&Path, &Path) -> io::Result<()>) -> Result<()> {
    // What can fail by itself comes first, while everything is as it was: a
    // space held elsewhere, no room for a copy, a program at the files.
    let ready = way
        .changes
        .iter()
        .map(Ready::of)
        .collect::<Result<Vec<_>>>()?;
    for one in &way.changes {
        close(&one.database)?;
    }

    let mut done: Vec<(&Path, PathBuf)> = Vec::new();
    for (change, ready) in way.changes.iter().zip(&ready) {
        let database = change.database.as_path();
        let aside = aside(database, now);
        match keep(database, &aside).and_then(|()| put(&ready.0, database)) {
            Ok(()) => {
                crate::log::info(
                    "back",
                    &format!("{} is kept as {}", database.display(), aside.display()),
                );
                done.push((database, aside));
            }
            Err(cause) => {
                if database.is_file() {
                    let _ = std::fs::remove_file(&aside);
                }
                for (database, aside) in done.iter().rev() {
                    if let Err(cause) = put(aside, database) {
                        crate::log::error(
                            "back",
                            &format!(
                                "{} is still {}: {cause}",
                                database.display(),
                                aside.display()
                            ),
                        );
                    }
                }
                return Err(failed(database, &cause));
            }
        }
    }
    Ok(())
}

fn failed(database: &Path, cause: &dyn std::fmt::Display) -> Error {
    Error::refused("back.failed")
        .param("path", database.display().to_string())
        .param("cause", cause.to_string())
}

/// A copy written out beside the database it takes the place of, and held to
/// what it should be. What was not used goes with it.
struct Ready(PathBuf);

impl Ready {
    fn of(change: &Change) -> Result<Self> {
        if let Some(folder) = &change.space
            && let Hold::Elsewhere(holder) = lock::check(folder)
        {
            return Err(Error::refused("back.heldElsewhere")
                .param("path", folder.path().display().to_string())
                .param("machine", holder.machine));
        }
        let ready = Self(change.database.with_file_name(".kilna-back.db"));
        ready.remove();
        let copy = Connection::open_with_flags(
            &change.copy,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
        )?;
        backup::write_database(&copy, &ready.0)?;
        if change.space.is_some() {
            backup::check(&ready.0)?;
        } else {
            let written = db::open_raw(&ready.0)?;
            let whole: String = written.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
            if whole != "ok" {
                return Err(Error::refused("backup.damaged")
                    .param("path", change.copy.display().to_string())
                    .param("cause", whole));
            }
        }
        std::fs::File::options()
            .write(true)
            .open(&ready.0)?
            .sync_all()?;
        Ok(ready)
    }

    fn remove(&self) {
        for one in backup::beside(&self.0)
            .iter()
            .chain(std::iter::once(&self.0))
        {
            let _ = std::fs::remove_file(one);
        }
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Bring a database into one file: what its log holds is written into it, and
/// the log goes. Left beside another database, it would be read into that one.
/// SQLite does it only for the last at the files, so nobody else is.
fn close(database: &Path) -> Result<()> {
    let closed = || -> Result<bool> {
        let conn = db::open_raw(database)?;
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        let mode: String = conn.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
        Ok(mode == "delete")
    };
    let is_closed = closed().unwrap_or_else(|cause| {
        crate::log::warn("back", &format!("{}: {cause}", database.display()));
        false
    });
    let [log, _] = backup::beside(database);
    if is_closed && !log.is_file() {
        return Ok(());
    }
    Err(Error::refused("back.inUse").param("path", database.display().to_string()))
}

/// Where today's database is kept: beside its place, as files replaced by a
/// backup are, and not among the copies, where the oldest are let go of.
fn aside(database: &Path, now: &str) -> PathBuf {
    let stamp = backup::stamp(now);
    (1..)
        .map(|count| {
            let more = if count == 1 {
                String::new()
            } else {
                format!("~{count}")
            };
            database.with_extension(format!("replaced-{stamp}{more}.db"))
        })
        .find(|path| !path.exists())
        .unwrap_or_else(|| database.with_extension("replaced.db"))
}

/// Give a file a second name: at once, and where the disk knows no such thing,
/// by a copy.
fn keep(database: &Path, aside: &Path) -> io::Result<()> {
    std::fs::hard_link(database, aside).or_else(|_| std::fs::copy(database, aside).map(drop))
}

#[cfg(test)]
mod tests;
