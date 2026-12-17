//! Looking after the open space (v0.114): the copies kilna keeps of it and
//! putting one back, how much room it takes and giving some back, an
//! examination of it, and how long its history is kept.
//!
//! Off the main thread where the work is files or the whole database, as in
//! `data.rs`.

use tauri::State;

use crate::error::{Error, Result};
use crate::space;
use crate::state::AppState;
use crate::upkeep::{self, Compacted, Examination, SetAside, Storage};

/// Put a backup back over the open space - one kilna kept, or a file the
/// person took - without a restart. What stood before is kept first, and the
/// path of that copy is what comes back.
///
/// Refused while anything is going, as opening another space is: a run would
/// finish into a workspace that is no longer the one it began in.
///
/// The copy holds the database only, so its records and the files on disk
/// may not agree (8039 p.2): files attached since are named by nothing, and
/// files deleted for good since are named and gone. How many of each comes
/// back with the path, for the window to offer the examination (v0.220).
#[tauri::command(async)]
pub fn restore_backup(state: State<'_, AppState>, path: String) -> Result<Restored> {
    super::spaces::nothing_going(&state)?;
    let restored = restore_from(&state, std::path::Path::new(&path));
    // The copy of what stood before goes to the cloud too (v0.222).
    super::cloud_copies::nudge();
    restored
}

/// Put the copy at `path` back over the open space, and say how far its
/// records and the files on the disk part. The caller has made sure nothing
/// is going.
pub(super) fn restore_from(state: &AppState, path: &std::path::Path) -> Result<Restored> {
    let aside = state.restore(path)?;
    crate::log::info(
        "backup",
        &format!(
            "restored {}; what stood before is {}",
            path.display(),
            aside.display()
        ),
    );
    let media = state.media_dir()?;
    let files = upkeep::look_at_files(&state.conn(), &media)?;
    Ok(Restored {
        before: aside.display().to_string(),
        lost: files.lost.len(),
        stray: files.stray.len(),
    })
}

/// A backup put back: where what stood before was kept, and how far the
/// space's files and its records part.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub before: String,
    /// Records whose file is not on disk.
    pub lost: usize,
    /// Files of the space no record names.
    pub stray: usize,
}

/// How much room the open space takes, by what takes it.
#[tauri::command(async)]
pub fn storage_report(state: State<'_, AppState>) -> Result<Storage> {
    let folder = state.folder();
    let media = state.media_dir()?;
    upkeep::storage(&state.conn(), folder.path(), &folder.database(), &media)
}

/// Rewrite the open space's database without the room it no longer uses.
/// No row changes.
#[tauri::command(async)]
pub fn compact_workspace(state: State<'_, AppState>) -> Result<Compacted> {
    writable(&state)?;
    let database = state.path();
    upkeep::compact(&state.conn(), &database)
}

/// Examine the open space: the file itself, rows that name what is not
/// there, files lost from under their rows and files nothing names. Reads
/// only.
#[tauri::command(async)]
pub fn examine_workspace(state: State<'_, AppState>) -> Result<Examination> {
    let media = state.media_dir()?;
    upkeep::examine(&state.conn(), &media)
}

/// Set the files no record names aside, into a folder beside the space's
/// own (v0.220). Nothing is deleted.
#[tauri::command(async)]
pub fn set_aside_strays(state: State<'_, AppState>) -> Result<SetAside> {
    writable(&state)?;
    let media = state.media_dir()?;
    upkeep::set_aside(&state.conn(), &media, std::time::SystemTime::now())
}

/// Return the files set aside that a record names again; how many.
#[tauri::command(async)]
pub fn put_back_set_aside(state: State<'_, AppState>) -> Result<usize> {
    writable(&state)?;
    let media = state.media_dir()?;
    upkeep::put_back(&state.conn(), &media)
}

/// Give a lost copy kilna kept its bytes again, from a file the person has.
#[tauri::command(async)]
pub fn hand_back_file(state: State<'_, AppState>, asset_id: String, path: String) -> Result<()> {
    writable(&state)?;
    let media = state.media_dir()?;
    upkeep::hand_back(
        &state.conn(),
        &media,
        &asset_id,
        std::path::Path::new(&path),
    )
}

/// Files are moved only in a space this window may write: one held by
/// another kilna is read here, not kept.
fn writable(state: &AppState) -> Result<()> {
    if state.held_by().is_some() {
        return Err(Error::refused("space.readOnly"));
    }
    Ok(())
}

/// How long the open space keeps the read lines of its history, and where
/// they go after.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryKeeping {
    /// Days; `0` is for good.
    pub days: u32,
    /// The folder of pages the lines go to, a month each.
    pub archive: String,
}

fn keeping(state: &AppState) -> Result<HistoryKeeping> {
    let folder = state.folder();
    let manifest = space::Manifest::read(folder.path())?;
    Ok(HistoryKeeping {
        days: manifest
            .history_days
            .unwrap_or(crate::journal::RETENTION_DAYS),
        archive: folder.path().join(space::HISTORY_DIR).display().to_string(),
    })
}

/// How long the open space keeps its history.
#[tauri::command]
pub fn history_keeping(state: State<'_, AppState>) -> Result<HistoryKeeping> {
    keeping(&state)
}

/// Say how long the open space keeps its history: a number of days, or `0`
/// for good. Written in the space's own file, so it travels with the folder.
#[tauri::command]
pub fn set_history_days(state: State<'_, AppState>, days: u32) -> Result<HistoryKeeping> {
    space::keep_history(&state.folder(), days)?;
    keeping(&state)
}
