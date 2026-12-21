//! Folders on disk the workspace looks at: the media folder, and each work's
//! folder under it (ADR 0057).

use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, State};

use super::active;
use crate::error::{Error, Result};
use crate::folder::relocate::{MediaMovePlan, MediaMoveRequest, MediaMoved, MediaShift};
use crate::folder::{self, FolderMove, WorkFolder};
use crate::state::AppState;
use crate::work_files::WorkFiles;

/// The media folder of the active workspace on this machine, if one is set.
#[tauri::command]
pub fn media_root(state: State<'_, AppState>) -> Result<Option<String>> {
    let conn = state.conn();
    folder::root(&conn, &active(&conn)?)
}

/// Set the media folder of the active workspace, or forget it.
///
/// Written past the actions and the log, as which profile is open is: a
/// place on this machine is not part of the workspace a replay rebuilds or
/// a sync carries (ADR 0057), and on the next device it would name nothing.
///
/// The window may read what is under it from now on - the scope is widened
/// here as it is at start, because waiting for a restart to see the files
/// is a setting that looks broken. A folder set before stays readable until
/// the window closes: narrowing the scope could shut out the new folder when
/// it lies inside the old one, and the old one was the person's own choice.
#[tauri::command]
pub fn set_media_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<String>> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    folder::set_root(&conn, &profile_id, path.as_deref(), &crate::time::now())?;
    let root = folder::root(&conn, &profile_id)?;
    if let Some(root) = &root {
        allow(&app, root);
    }
    Ok(root)
}

/// What moving the media folder as asked would do (v0.192): which of the
/// works' folders go where, what holds one back, what stays behind.
#[tauri::command(async)]
pub fn media_move_plan(
    state: State<'_, AppState>,
    request: MediaMoveRequest,
) -> Result<MediaMovePlan> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    folder::relocate::plan(&conn, &profile_id, &request)
}

/// Move the media folder as the plan the person saw said: `seen` is its
/// moves. One gesture, one undo.
#[tauri::command(async)]
pub fn move_media_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    request: MediaMoveRequest,
    seen: Vec<MediaShift>,
) -> Result<MediaMoved> {
    let moved = {
        let conn = state.conn();
        let profile_id = active(&conn)?;
        crate::actions::media_folder::move_media_folder(&conn, &profile_id, &request, &seen)
    };
    // Refused on a folder something holds: what holds it is asked with
    // the space let go, for the search takes seconds (v0.264).
    let moved = moved.map_err(crate::holders::named)?;
    allow(&app, &moved.root);
    Ok(moved)
}

/// A work's folder on disk, and the files in it.
#[tauri::command(async)]
pub fn work_folder(state: State<'_, AppState>, work_id: String) -> Result<WorkFolder> {
    let conn = state.conn();
    let (work, config) = work_and_config(&conn, &work_id)?;
    folder::of_work(&conn, &config, &work)
}

/// Open a work's folder in the system's file manager, making it first if it
/// is not there (FR-04): a folder is made when it is first needed, and
/// opening it is needing it. There is no "make the folder" of its own - the
/// step stood between a person and the place they wanted to drop a file in.
#[tauri::command(async)]
pub fn open_work_folder(state: State<'_, AppState>, work_id: String) -> Result<WorkFolder> {
    let folder = {
        let conn = state.conn();
        let (work, config) = work_and_config(&conn, &work_id)?;
        folder::ensure(&conn, &config, &work)?
    };
    if let Some(path) = folder.path.as_deref() {
        tauri_plugin_opener::open_path(Path::new(path), None::<&str>).map_err(|cause| {
            Error::refused("folder.openFailed")
                .param("path", path)
                .param("cause", cause.to_string())
        })?;
    }
    Ok(folder)
}

/// Where the workspace keeps its own files - what a note's `media/<name>`
/// is read against.
#[tauri::command]
pub fn media_directory(state: State<'_, AppState>) -> Result<String> {
    Ok(state.media_dir()?.to_string_lossy().into_owned())
}

/// Open a file kilna looks at in the program the system opens it with - a
/// take in the player, a still in the viewer. Only a picture, a clip, a
/// sound or a plain document, and only under the media folder or the
/// workspace's own files: the window names the path, and a path the window
/// names must not become a way to run a program.
#[tauri::command(async)]
pub fn open_media(state: State<'_, AppState>, path: String) -> Result<()> {
    let conn = state.conn();
    let mut places: Vec<std::path::PathBuf> = folder::roots(&conn)?
        .into_iter()
        .map(std::path::PathBuf::from)
        .collect();
    places.push(state.media_dir()?);
    let target = Path::new(&path);
    if !folder::may_open(target, &places) {
        return Err(Error::refused("folder.notOpenable").param("path", path));
    }
    tauri_plugin_opener::open_path(target, None::<&str>).map_err(|cause| {
        Error::refused("folder.openFailed")
            .param("path", path.clone())
            .param("cause", cause.to_string())
    })
}

/// The folders the window may read a file from: every media folder, and the
/// workspace's own files.
fn places(state: &State<'_, AppState>) -> Result<Vec<std::path::PathBuf>> {
    let mut places: Vec<std::path::PathBuf> = folder::roots(&state.conn())?
        .into_iter()
        .map(std::path::PathBuf::from)
        .collect();
    places.push(state.media_dir()?);
    Ok(places)
}

/// A text, read for the viewer: a lyric, a subtitle track, notes (FR-14).
/// Only under the media folder or the workspace's own files, only a text,
/// and no more than the viewer shows.
#[tauri::command(async)]
pub fn read_text_file(state: State<'_, AppState>, path: String) -> Result<folder::TextFile> {
    folder::read_text(Path::new(&path), &places(&state)?)
}

/// What a clip or a sound says of itself, for the viewer's line under it
/// (v0.202, task 3213): read from its header, only where kilna looks.
#[tauri::command(async)]
pub fn read_media_facts(
    state: State<'_, AppState>,
    path: String,
) -> Result<crate::media_facts::MediaFacts> {
    let file = folder::readable_files(std::slice::from_ref(&path), &places(&state)?)?;
    crate::media_facts::read(&file[0]).map_err(|cause| {
        Error::refused("folder.readFailed")
            .param("path", path)
            .param("cause", cause.to_string())
    })
}

/// Save a copy of a file kilna looks at where the person said.
#[tauri::command(async)]
pub fn save_file_copy(
    state: State<'_, AppState>,
    source: String,
    destination: String,
) -> Result<()> {
    folder::save_copy(
        Path::new(&source),
        &places(&state)?,
        Path::new(&destination),
    )
}

/// Carry files out of the window to wherever they are let go - a folder of
/// the system's file manager, an editor's timeline, a chat (v0.202, task
/// 3209) - and answer whether they were let go somewhere that took them.
///
/// The drag is the system's: it is started on the window's own thread, the
/// one the system lets start one, while the button that began it is still
/// down. On Windows that call holds until the files are let go; elsewhere
/// it returns at once and says so later - either way this answers when it
/// is over. Only files kilna looks at go: under the media folder or the
/// space's own files. `picture` is what is drawn under the pointer, a PNG;
/// without one, kilna's own mark.
#[tauri::command(async)]
pub fn drag_files_out(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    paths: Vec<String>,
    picture: Option<Vec<u8>>,
) -> Result<bool> {
    let files = folder::readable_files(&paths, &places(&state)?)?;
    let picture = picture
        .filter(|bytes| bytes.starts_with(PNG))
        .unwrap_or_else(|| MARK.to_vec());
    let (tell, heard) = std::sync::mpsc::channel::<std::result::Result<bool, String>>();
    let on = window.clone();
    window
        .run_on_main_thread(move || {
            let told = tell.clone();
            let done = move |result: drag::DragResult, _: drag::CursorPosition| {
                let _ = told.send(Ok(matches!(result, drag::DragResult::Dropped)));
            };
            if let Err(cause) = start_drag(&on, files, picture, done) {
                let _ = tell.send(Err(cause));
            }
        })
        .map_err(|cause| Error::refused("folder.dragFailed").param("cause", cause.to_string()))?;
    match heard.recv() {
        Ok(Ok(dropped)) => Ok(dropped),
        Ok(Err(cause)) => Err(Error::refused("folder.dragFailed").param("cause", cause)),
        // The window went before the drag said how it ended.
        Err(_) => Ok(false),
    }
}

/// What every PNG begins with: a picture that is not one is not handed to
/// the system, which on macOS stops the program on it.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// kilna's mark, drawn under the pointer for a file with no picture.
const MARK: &[u8] = include_bytes!("../../icons/32x32.png");

/// The system's drag of `files`, from the window, on its own thread.
fn start_drag(
    window: &tauri::WebviewWindow,
    files: Vec<std::path::PathBuf>,
    picture: Vec<u8>,
    done: impl Fn(drag::DragResult, drag::CursorPosition) + Send + 'static,
) -> std::result::Result<(), String> {
    let item = drag::DragItem::Files(files);
    let image = drag::Image::Raw(picture);
    let options = drag::Options::default();
    #[cfg(target_os = "linux")]
    {
        let gtk = window.gtk_window().map_err(|cause| cause.to_string())?;
        drag::start_drag(&gtk, item, image, done, options).map_err(|cause| cause.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        drag::start_drag(window, item, image, done, options).map_err(|cause| cause.to_string())
    }
}

/// The folder of a work that is there, or why it is not.
fn folder_there(
    conn: &rusqlite::Connection,
    work: &crate::work::Work,
    config: &crate::profile::config::ProfileConfig,
) -> Result<std::path::PathBuf> {
    let found = folder::locate(conn, config, work)?;
    match (found.state, found.path) {
        (folder::FolderState::Found, Some(path)) => Ok(std::path::PathBuf::from(path)),
        _ => Err(Error::refused("folder.fileMissing").param("path", work.title.clone())),
    }
}

/// A work's files as one list (v0.189): its folder's and its records',
/// with what each is to it and the other names its bytes go by.
#[tauri::command(async)]
pub fn work_files(state: State<'_, AppState>, work_id: String) -> Result<WorkFiles> {
    let conn = state.conn();
    let (work, config) = work_and_config(&conn, &work_id)?;
    crate::work_files::of_work(&conn, &config, &work)
}

/// Rename a file of a work on disk (FR-14, v0.189) - in its folder, or a
/// recorded one named where it lay - and answer with its path now. Its
/// rows follow it, and so does the work's finished file when it is the
/// one; an undo gives the name back.
#[tauri::command(async)]
pub fn rename_work_file(
    state: State<'_, AppState>,
    work_id: String,
    path: String,
    name: String,
) -> Result<String> {
    crate::actions::file::rename(&state.conn(), &work_id, &path, &name)
}

/// Move files of a work's folder into a folder inside it, made when it is
/// not there (v0.201): one gesture, one undo. Answers with how many moved.
#[tauri::command(async)]
pub fn move_work_files(
    state: State<'_, AppState>,
    work_id: String,
    paths: Vec<String>,
    into: String,
) -> Result<usize> {
    crate::actions::file::move_into(&state.conn(), &work_id, &paths, &into)
}

/// The files of a work's folder a missing file of it may be now: called
/// what it was, a copy's ` (2)` given or taken away (v0.189).
#[tauri::command(async)]
pub fn found_again(
    state: State<'_, AppState>,
    work_id: String,
    asset_id: String,
) -> Result<Vec<folder::FolderFile>> {
    let conn = state.conn();
    let (work, config) = work_and_config(&conn, &work_id)?;
    crate::work_files::found_again(&conn, &config, &work, &asset_id)
}

/// Put a file of a work's folder into the system's recycle bin (FR-14) -
/// never deleted outright: what a person throws away by a slip of the hand
/// is brought back where every other file they threw away is. The folder
/// itself is never removed this way.
///
/// A record of the work naming the file goes to kilna's trash with it
/// (v0.189): a cover thrown away is no cover, and a row left pointing at
/// the recycle bin would stand in the list as a file gone missing.
#[tauri::command(async)]
pub fn trash_folder_file(
    state: State<'_, AppState>,
    work_id: String,
    relative: String,
) -> Result<WorkFolder> {
    let conn = state.conn();
    let (work, config) = work_and_config(&conn, &work_id)?;
    let at = folder_there(&conn, &work, &config)?;
    let path = folder::file_in(&at, &relative)?;
    let records: Vec<String> = crate::asset::for_work(&conn, &work_id)?
        .into_iter()
        .filter(|record| folder::same_place(Path::new(&record.path), &path))
        .map(|record| record.id)
        .collect();
    trash::delete(&path).map_err(|cause| {
        Error::refused("folder.trashFailed")
            .param("path", relative.clone())
            .param("cause", cause.to_string())
    })?;
    for id in records {
        crate::actions::asset::detach(&conn, &id)?;
    }
    folder::of_work(&conn, &config, &work)
}

/// The folders a rename of a work's title leaves under the old name: its
/// own, and those of the works made from it, when the kind's template reads
/// the title. What the window offers to move after a rename, before it
/// moves anything.
#[tauri::command(async)]
pub fn work_folder_moves(
    state: State<'_, AppState>,
    work_id: String,
    old_title: String,
) -> Result<Vec<FolderMove>> {
    folder::moves_after_rename(&state.conn(), &work_id, &old_title)
}

/// Move the folders a rename of a work's title left under the old name to
/// the name it has now, and answer with what was moved.
///
/// Written past the actions and the log, as the media folder is: where a
/// work's folder lies is a place on this machine, never part of the
/// workspace a replay rebuilds or a sync carries (ADR 0057). The rows that
/// named a file in a moved folder are pointed at it where it now lies -
/// paths of this machine too, which no replay rebuilds.
#[tauri::command(async)]
pub fn move_work_folders(
    state: State<'_, AppState>,
    work_id: String,
    old_title: String,
) -> Result<Vec<FolderMove>> {
    let moved = folder::move_after_rename(&state.conn(), &work_id, &old_title);
    // What holds a folder that would not move is asked with the space let
    // go (v0.264).
    moved.map_err(crate::holders::named)
}

fn work_and_config(
    conn: &rusqlite::Connection,
    work_id: &str,
) -> Result<(crate::work::Work, crate::profile::config::ProfileConfig)> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    Ok((work, config))
}

/// Let the window read the files under `root`. Said, not raised, when it
/// cannot: the setting still holds, and the Files tab then shows names where
/// pictures would be.
pub fn allow(app: &AppHandle, root: &str) {
    if let Err(cause) = app
        .asset_protocol_scope()
        .allow_directory(Path::new(root), true)
    {
        crate::log::error(
            "folder",
            &format!("the window may not read {root}: {cause}"),
        );
    }
}

/// The event a reading for duplicates says how far it has got on.
pub const DUPLICATES_PROGRESS: &str = "duplicates:progress";

/// The files held twice (v0.190, ADR 0110): in one work, or - with no work
/// named - under the space's whole media folder and wherever it records a
/// file. The disk is read with the space's connection let go of, and the
/// window is told how far the reading has got.
#[tauri::command(async)]
pub fn find_duplicates(
    app: AppHandle,
    state: State<'_, AppState>,
    work_id: Option<String>,
) -> Result<crate::duplicates::Duplicates> {
    let scope = match work_id {
        Some(work_id) => crate::duplicates::Scope::Work(work_id),
        None => crate::duplicates::Scope::Space(active(&state.conn())?),
    };
    crate::duplicates::find(|| state.conn(), &scope, &|progress| {
        let _ = app.emit(DUPLICATES_PROGRESS, progress);
    })
}

/// Keep one name of each content and send the others to the recycle bin,
/// the rows that named them pointed at the one kept (v0.190): one gesture,
/// so one undo brings every file of it back.
#[tauri::command(async)]
pub fn merge_files(
    state: State<'_, AppState>,
    sets: Vec<crate::actions::file::MergeSet>,
) -> Result<crate::actions::file::Merged> {
    crate::actions::file::merge(&state.conn(), &sets)
}

/// The files of a work's folder the space's template names otherwise, each
/// with the name it would take (v0.191): shown before anything is renamed.
#[tauri::command]
pub fn rename_plan(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<Vec<crate::naming::plan::Renaming>> {
    let conn = state.conn();
    let work =
        crate::work::get(&conn, &work_id)?.ok_or_else(|| Error::not_found("work", &work_id))?;
    crate::naming::plan::for_work(&conn, &work)
}

/// Rename the files of a work's folder as the plan shown said (v0.191): one
/// gesture, one undo.
#[tauri::command]
pub fn rename_by_template(
    state: State<'_, AppState>,
    work_id: String,
    plan: Vec<crate::naming::plan::Renaming>,
) -> Result<usize> {
    crate::actions::file::rename_by_template(&state.conn(), &work_id, &plan)
}

/// Rename files chosen together, as the dialog showed them (v0.263): one
/// gesture, one undo.
#[tauri::command]
pub fn rename_chosen(
    state: State<'_, AppState>,
    work_id: String,
    plan: Vec<crate::naming::plan::Renaming>,
) -> Result<usize> {
    crate::actions::file::rename_chosen(&state.conn(), &work_id, &plan)
}

/// How a space keeps its files when it has not said (v0.191): what the
/// settings show before the space's own way is written.
#[tauri::command]
pub fn files_config_default() -> crate::profile::config::FilesConfig {
    crate::profile::config::FilesConfig::default()
}

/// The language the window speaks, said at its start and on every change:
/// what a space that pins none names its files' roles in (v0.191).
#[tauri::command]
pub fn window_language(language: String) {
    crate::naming::set_window_language(&language);
}

/// What a naming of the space's files calls an example file, for the
/// settings to show while the template is typed (v0.191).
#[tauri::command]
pub fn name_example(
    naming: crate::profile::config::Naming,
    file: crate::naming::ExampleFile,
) -> crate::naming::NameExample {
    crate::naming::example(&naming, &file)
}
