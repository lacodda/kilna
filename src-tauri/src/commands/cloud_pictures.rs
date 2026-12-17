//! The pictures of files only the cloud holds, from the window (v0.221, ADR
//! 0122).
//!
//! A runner of its own asks the space's storage plugin for the small
//! picture of each such file, one at a time, beside the transfers: those
//! the window shows first, then the rest in the order of their steps. It
//! asks only a plugin that offers `picture`, holds the space only to read
//! what to ask and to write down the answer, and says each picture got as
//! [`PICTURED_EVENT`]. The large picture is asked for when the window opens
//! the file.
//!
//! Every write here is to this machine's record of the cloud and to the
//! space's own files, never to the space's log.

use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, State};

use super::active;
use super::cloud::{keeper, placed_space};
use crate::cloud::{pictures, place_of, record};
use crate::error::{Error, Result};
use crate::plugin::Run;
use crate::plugin::storage::{Keeper, PICTURE, Picture};
use crate::state::AppState;

/// Said when a small picture was got: the window draws its tile again.
pub const PICTURED_EVENT: &str = "cloud:pictured";

/// How long one small picture may take to come.
const SMALL_WITHIN: Duration = Duration::from_secs(60);

/// How long one large picture may take to come.
const LARGE_WITHIN: Duration = Duration::from_secs(120);

/// How long the runner rests when there is nothing to ask, or the cloud
/// would not answer, before it looks again by itself.
const REST: Duration = Duration::from_secs(10 * 60);

/// How long it rests after a call that failed: a cloud that cannot be
/// reached is asked once a minute, not a few thousand times in a row.
const AFTER_FAILURE: Duration = Duration::from_secs(60);

/// How many of the window's files wait to be asked first.
const FIRST_KEPT: usize = 500;

/// What the runner works through, for one space.
#[derive(Default)]
struct Work {
    space: PathBuf,
    /// The keys the window shows, the newest it showed first.
    first: VecDeque<String>,
    /// The rest, in the order of their steps; read again once it is empty
    /// and the record may have more.
    rest: VecDeque<String>,
    /// Whether the record may have files the rest does not list.
    stale: bool,
    /// The files whose call failed: not asked again while the space is
    /// open.
    failed: BTreeSet<String>,
}

static WORK: Mutex<Option<Work>> = Mutex::new(None);

/// Raised to have the runner look now, not at its next round.
static NUDGE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// A stop never asked for: a picture is asked for to its end.
static NEVER: AtomicBool = AtomicBool::new(false);

fn nudge() {
    let (asked, wake) = &NUDGE;
    if let Ok(mut asked) = asked.lock() {
        *asked = true;
        wake.notify_one();
    }
}

fn rest(how_long: Duration) {
    let (asked, wake) = &NUDGE;
    let Ok(guard) = asked.lock() else {
        std::thread::sleep(how_long);
        return;
    };
    let mut guard = wake
        .wait_timeout_while(guard, how_long, |asked| !*asked)
        .map_or_else(|poisoned| poisoned.into_inner().0, |(guard, _)| guard);
    *guard = false;
}

/// The work of `space`, begun again when another space was open.
fn work_of<'a>(held: &'a mut Option<Work>, space: &Path) -> &'a mut Work {
    if held.as_ref().is_some_and(|work| work.space != space) {
        *held = None;
    }
    held.get_or_insert_with(|| Work {
        space: space.to_path_buf(),
        stale: true,
        ..Work::default()
    })
}

/// Put `keys` ahead of every other, in their order: the window's newest
/// ask goes first, and a file it asked for before moves up with it.
fn put_first(work: &mut Work, keys: Vec<String>) {
    work.first.retain(|key| !keys.contains(key));
    for key in keys.into_iter().rev() {
        work.first.push_front(key);
    }
    work.first.truncate(FIRST_KEPT);
}

/// The cloud was read again, or a file left the disk: the record may have
/// files to ask about that the runner does not list.
pub fn refresh() {
    if let Ok(mut held) = WORK.lock()
        && let Some(work) = held.as_mut()
    {
        work.stale = true;
    }
    nudge();
}

/// Start the runner. Called once, at setup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            match step(&app) {
                Ok(Asked::Next) => {}
                Ok(Asked::Nothing) => rest(REST),
                Ok(Asked::Failed) | Err(_) => rest(AFTER_FAILURE),
            }
        }
    });
}

/// What one round did.
enum Asked {
    /// Asked about a file, or about none that was still to be: the next at
    /// once.
    Next,
    /// Nothing to ask, or no one to ask it of.
    Nothing,
    /// The call failed.
    Failed,
}

/// Ask about the next file, when one waits.
fn step(app: &AppHandle) -> Result<Asked> {
    let state = app.state::<AppState>();
    // A space opened for reading only is another machine's to look after.
    if state.held_by().is_some() {
        return Ok(Asked::Nothing);
    }
    let space = state.path();
    let media = state.media_dir()?;
    let (profile_id, plugin, known) = {
        let conn = state.conn();
        let profile_id = active(&conn)?;
        let config = crate::profile::config_for(&conn, &profile_id)?;
        let cloud = config.files().cloud;
        let Some((plugin, _)) = cloud.place() else {
            return Ok(Asked::Nothing);
        };
        let plugin = plugin.to_owned();
        let Some(root) = crate::folder::root(&conn, &profile_id)?.map(PathBuf::from) else {
            return Ok(Asked::Nothing);
        };
        let Ok(mut held) = WORK.lock() else {
            return Ok(Asked::Nothing);
        };
        let work = work_of(&mut held, &space);
        let key = match work.first.pop_front() {
            Some(key) => key,
            None => {
                if work.rest.is_empty() && work.stale {
                    work.rest = pictures::wanted(&conn, &profile_id, &root)?.into();
                    work.stale = false;
                }
                match work.rest.pop_front() {
                    Some(key) => key,
                    None => return Ok(Asked::Nothing),
                }
            }
        };
        if work.failed.contains(&key) {
            return Ok(Asked::Next);
        }
        let Some(known) = pictures::still_wanted(&conn, &profile_id, &root, &key)? else {
            return Ok(Asked::Next);
        };
        (profile_id, plugin, known)
    };
    // A plugin that offers no pictures is asked for none: what is left
    // waits until the space names one that does.
    let Ok(ready) = keeper(&state, &plugin, PICTURE) else {
        forget_all(&space);
        return Ok(Asked::Nothing);
    };
    if !ready
        .storage
        .as_ref()
        .is_some_and(|storage| storage.offers(PICTURE))
    {
        forget_all(&space);
        return Ok(Asked::Nothing);
    }
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: None,
    };
    let got = keeper.picture(
        &known.remote,
        Picture::Thumb,
        &pictures::small_path(&media, &known.key),
        Run {
            limit: SMALL_WITHIN,
            cancel: &NEVER,
            on_progress: &mut |_| {},
        },
    );
    // Another space opened while it was asked: its record is not this one.
    if state.path() != space {
        return Ok(Asked::Next);
    }
    match got {
        Ok(pictured) => {
            let conn = state.conn();
            pictures::answered(
                &conn,
                &profile_id,
                &known.key,
                pictured,
                &crate::time::now(),
            )?;
            drop(conn);
            if pictured {
                let _ = app.emit(PICTURED_EVENT, ());
            }
            Ok(Asked::Next)
        }
        Err(error) => {
            crate::log::warn(
                "cloud",
                &format!("could not get the picture of {}: {error}", known.remote),
            );
            if let Ok(mut held) = WORK.lock() {
                work_of(&mut held, &space).failed.insert(known.key);
            }
            Ok(Asked::Failed)
        }
    }
}

/// Let go of what the runner meant to ask in `space`: no one answers there.
fn forget_all(space: &Path) {
    if let Ok(mut held) = WORK.lock() {
        let work = work_of(&mut held, space);
        work.first.clear();
        work.rest.clear();
    }
}

/// Ask the cloud first for the pictures of these files - the ones the window
/// shows - before the rest. Paths the space's cloud holds nothing of are
/// passed over.
#[tauri::command]
pub fn cloud_pictures_first(state: State<'_, AppState>, paths: Vec<String>) -> Result<()> {
    let space = state.path();
    let conn = state.conn();
    let Ok((_, root, folder)) = placed_space(&conn) else {
        return Ok(());
    };
    drop(conn);
    let keys: Vec<String> = paths
        .iter()
        .filter_map(|path| place_of(&root, &folder, Path::new(path)))
        .map(|placed| placed.key)
        .collect();
    if keys.is_empty() {
        return Ok(());
    }
    if let Ok(mut held) = WORK.lock() {
        put_first(work_of(&mut held, &space), keys);
    }
    nudge();
    Ok(())
}

/// The large picture of a file only the cloud holds, to look at: kept in
/// the space's own files once it came, with the [`pictures::LARGE_KEPT`]
/// last looked at. None when the cloud keeps no picture of it, or its plugin
/// offers none.
#[tauri::command(async)]
pub fn cloud_picture(
    state: State<'_, AppState>,
    path: String,
    language: Option<String>,
) -> Result<Option<String>> {
    let media = state.media_dir()?;
    let (profile_id, plugin, known) = {
        let conn = state.conn();
        let (profile_id, root, folder) = placed_space(&conn)?;
        let plugin = crate::profile::config_for(&conn, &profile_id)?
            .files()
            .cloud
            .plugin
            .unwrap_or_default();
        let known = place_of(&root, &folder, Path::new(&path))
            .map(|placed| record::get(&conn, &profile_id, &placed.key))
            .transpose()?
            .flatten()
            .ok_or_else(|| Error::refused("cloud.notKnown").param("path", path.clone()))?;
        (profile_id, plugin, known)
    };
    let large = pictures::large_path(&media, &known.key);
    if large.is_file() {
        return Ok(Some(large.to_string_lossy().into_owned()));
    }
    let ready = keeper(&state, &plugin, PICTURE)?;
    if !ready
        .storage
        .as_ref()
        .is_some_and(|storage| storage.offers(PICTURE))
    {
        return Ok(None);
    }
    if let Some(folder) = large.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let keeper = Keeper {
        path: &ready.path,
        settings: &ready.settings,
        language: language.as_deref(),
    };
    let got = keeper.picture(
        &known.remote,
        Picture::Preview,
        &large,
        Run {
            limit: LARGE_WITHIN,
            cancel: &NEVER,
            on_progress: &mut |_| {},
        },
    )?;
    if got {
        pictures::prune_large(&media);
        return Ok(Some(large.to_string_lossy().into_owned()));
    }
    // The cloud keeps no picture of it: the tile need not ask either.
    if known.preview.is_none() && known.pictured_at.is_none() {
        let conn = state.conn();
        pictures::answered(&conn, &profile_id, &known.key, false, &crate::time::now())?;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_the_window_shows_go_first_the_newest_ahead() {
        let mut held = None;
        let work = work_of(&mut held, Path::new("one"));
        assert!(work.stale, "a space begun is read");
        put_first(work, vec!["a".into(), "b".into()]);
        put_first(work, vec!["c".into(), "a".into()]);
        assert_eq!(work.first, ["c", "a", "b"]);

        put_first(work, (0..FIRST_KEPT + 5).map(|n| n.to_string()).collect());
        assert_eq!(work.first.len(), FIRST_KEPT);
        assert_eq!(work.first.front().map(String::as_str), Some("0"));

        work.failed.insert("x".into());
        let same = work_of(&mut held, Path::new("one"));
        assert!(same.failed.contains("x"), "the same space keeps its work");
        let other = work_of(&mut held, Path::new("another"));
        assert!(other.first.is_empty() && other.failed.is_empty());
    }
}
