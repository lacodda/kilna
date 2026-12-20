//! The playlists of the space (v0.251, ADR 0146): made, edited, put in order,
//! and the releases put in them.

use tauri::State;

use super::active;
use crate::actions;
use crate::error::Result;
use crate::playlist::{self, NewPlaylist, Playlist, PlaylistItem, PlaylistPatch, PlaylistView};
use crate::state::AppState;
use crate::trash::Entity;

/// The playlists of the space, in the owner's order, each with what is in it.
#[tauri::command]
pub fn list_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistView>> {
    let conn = state.conn();
    playlist::views(&conn, &active(&conn)?)
}

/// The releases that can stand in a playlist, the latest first: what one is
/// filled from.
#[tauri::command]
pub fn list_playlist_releases(state: State<'_, AppState>) -> Result<Vec<PlaylistItem>> {
    let conn = state.conn();
    playlist::can_hold(&conn, &active(&conn)?)
}

/// The releases no playlist by subject holds, the latest first (v0.252): what
/// is left to sort.
#[tauri::command]
pub fn list_unsorted_releases(state: State<'_, AppState>) -> Result<Vec<PlaylistItem>> {
    let conn = state.conn();
    playlist::unsorted(&conn, &active(&conn)?)
}

#[tauri::command]
pub fn create_playlist(state: State<'_, AppState>, playlist: NewPlaylist) -> Result<Playlist> {
    actions::playlist::create(&state.conn(), playlist)
}

#[tauri::command]
pub fn update_playlist(
    state: State<'_, AppState>,
    id: String,
    patch: PlaylistPatch,
) -> Result<Playlist> {
    actions::playlist::update(&state.conn(), &id, patch)
}

/// Put a playlist at `index` among those it stands with: the ones kept, or
/// the ones set aside.
#[tauri::command]
pub fn move_playlist(state: State<'_, AppState>, id: String, index: usize) -> Result<()> {
    actions::playlist::move_to(&state.conn(), &id, index)
}

/// Throw a playlist away - into the trash, with what stood in it; the
/// releases stay where they are.
#[tauri::command]
pub fn delete_playlist(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Playlist, &id)
}

/// Put releases in a playlist, as one gesture: how many were not in it yet.
#[tauri::command]
pub fn add_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    release_ids: Vec<String>,
) -> Result<usize> {
    actions::playlist::add_many(&state.conn(), &playlist_id, &release_ids)
}

/// Take releases out of a playlist, as one gesture: how many were in it.
#[tauri::command]
pub fn remove_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    release_ids: Vec<String>,
) -> Result<usize> {
    actions::playlist::remove_many(&state.conn(), &playlist_id, &release_ids)
}

/// Put a release at `index` of a playlist put in order by hand.
#[tauri::command]
pub fn move_in_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    release_id: String,
    index: usize,
) -> Result<()> {
    actions::playlist::move_item(&state.conn(), &playlist_id, &release_id, index)
}
