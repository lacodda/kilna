//! Files copied into the workspace: covers, clips, references.

use tauri::State;

use super::active;

/// Tell the window a thing's folder followed it, when one did (v0.258):
/// the paths of its files changed under the lists that show them.
pub(crate) fn tell_if_moved(app: &tauri::AppHandle, moved: bool) {
    use tauri::Emitter;
    if moved {
        let _ = app.emit(asset::home::MOVED_EVENT, ());
    }
}
use crate::actions;
use crate::actions::asset::Twin;
use crate::asset::{self, Asset, NewAsset};
use crate::error::Result;
use crate::state::AppState;

/// Bring a file into the workspace for a work, a release or a style.
/// `twin` is what the person chose for a file the space already has, when
/// the space asked (v0.191).
#[tauri::command(async)]
pub fn attach_asset(
    state: State<'_, AppState>,
    source: String,
    asset: NewAsset,
    twin: Option<Twin>,
) -> Result<Asset> {
    let media = state.media_dir()?;
    actions::asset::bring(&state.conn(), &media, &source, asset, twin)
}

/// The files attached to a work, oldest first.
#[tauri::command]
pub fn list_work_assets(state: State<'_, AppState>, work_id: String) -> Result<Vec<Asset>> {
    asset::for_work(&state.conn(), &work_id)
}

/// The files attached to a release, oldest first.
#[tauri::command]
pub fn list_release_assets(state: State<'_, AppState>, release_id: String) -> Result<Vec<Asset>> {
    asset::for_release(&state.conn(), &release_id)
}

/// The cover of every work that has one, by work id — one read for a
/// catalogue of two hundred rows.
#[tauri::command]
pub fn list_covers(state: State<'_, AppState>) -> Result<Vec<(String, String)>> {
    let conn = state.conn();
    asset::covers_of(&conn, &active(&conn)?)
}

#[tauri::command]
pub fn detach_asset(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::asset::detach(&state.conn(), &id)
}

/// Attach a pasted picture to a work: a candidate for its cover, taken
/// straight from a generator's page. The window sends the bytes, as it does
/// for a scene's frame.
#[tauri::command(async)]
pub fn paste_asset(
    state: State<'_, AppState>,
    bytes: Vec<u8>,
    name: String,
    asset: NewAsset,
    twin: Option<Twin>,
) -> Result<Asset> {
    let media = state.media_dir()?;
    actions::asset::paste(&state.conn(), &media, &bytes, &name, asset, twin)
}

/// Make a picture the work's cover - the final one, the release's preview.
#[tauri::command]
pub fn choose_cover(state: State<'_, AppState>, id: String) -> Result<Asset> {
    actions::asset::choose_cover(&state.conn(), &id)
}

/// Make a picture lying in its work's folder the work's cover - recorded
/// where it lies, never copied (v0.189).
#[tauri::command]
pub fn choose_cover_file(
    state: State<'_, AppState>,
    work_id: String,
    path: String,
) -> Result<Asset> {
    let media = state.media_dir()?;
    actions::asset::choose_cover_file(&state.conn(), &media, &work_id, &path)
}

/// Record pictures of a work's folder as candidates for its cover, where
/// they lie (v0.201): one gesture, one undo. Answers with how many.
#[tauri::command]
pub fn mark_candidates(
    state: State<'_, AppState>,
    work_id: String,
    paths: Vec<String>,
) -> Result<usize> {
    let media = state.media_dir()?;
    actions::asset::mark_candidates(&state.conn(), &media, &work_id, &paths)
}

/// Point a record whose file went missing at the file it is now (v0.189).
#[tauri::command]
pub fn relink_asset(state: State<'_, AppState>, id: String, path: String) -> Result<Asset> {
    actions::asset::relink(&state.conn(), &id, &path)
}

/// Call a file kilna keeps in the space's own `media/` something, or - with
/// nothing - show it by the name it arrived under again (FR-14). A file
/// anywhere else is renamed on disk: see `rename_work_file`.
#[tauri::command]
pub fn rename_asset(
    state: State<'_, AppState>,
    id: String,
    label: Option<String>,
) -> Result<Asset> {
    actions::asset::rename(&state.conn(), &id, label.as_deref())
}

/// Send a file kilna keeps in the workspace's own `media/` to its work's
/// folder - the opposite of copying it in. Off the main thread: the bytes
/// move on disk, and across drives that is a copy.
#[tauri::command(async)]
pub fn move_asset_to_folder(state: State<'_, AppState>, id: String) -> Result<Asset> {
    actions::asset::move_to_folder(&state.conn(), &id)
}

/// The bytes of a file of the workspace, for the window to draw on: a cover
/// exported with the channel's mark laid over it is composed in the window,
/// and a picture fetched from the asset protocol would taint the canvas.
#[tauri::command(async)]
pub fn asset_bytes(state: State<'_, AppState>, id: String) -> Result<tauri::ipc::Response> {
    let found = asset::get(&state.conn(), &id)?
        .ok_or_else(|| crate::error::Error::not_found("asset", &id))?;
    let bytes = std::fs::read(&found.path).map_err(|cause| {
        crate::log::warn("asset", &format!("could not read {}: {cause}", found.path));
        crate::error::Error::refused("asset.fileMissing").param("path", found.path.clone())
    })?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Write a picture the window composed to a place the person chose: a cover
/// with the channel's mark laid over it, ready to upload. Not an asset - it
/// is a copy for somewhere else, made again whenever it is needed.
#[tauri::command(async)]
pub fn save_picture(path: String, bytes: Vec<u8>) -> Result<()> {
    std::fs::write(&path, bytes).map_err(|cause| {
        crate::error::Error::refused("asset.saveFailed")
            .param("path", path)
            .param("cause", cause.to_string())
    })
}
