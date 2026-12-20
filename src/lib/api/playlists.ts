import { invoke } from '@tauri-apps/api/core'
import type {
  NewPlaylist,
  Playlist,
  PlaylistItem,
  PlaylistPatch,
  PlaylistView,
} from '@/lib/api/types'

// Playlists: what a channel gathers its releases into (ADR 0146).

/** Every playlist in the owner's order, each with what is in it. */
export const listPlaylists = () => invoke<PlaylistView[]>('list_playlists')
/** The releases that can stand in one, the latest first. */
export const listPlaylistReleases = () => invoke<PlaylistItem[]>('list_playlist_releases')
/** The ones no playlist by subject holds: what is left to sort (v0.252). */
export const listUnsortedReleases = () => invoke<PlaylistItem[]>('list_unsorted_releases')
export const createPlaylist = (playlist: NewPlaylist) =>
  invoke<Playlist>('create_playlist', { playlist })
export const updatePlaylist = (id: string, patch: PlaylistPatch) =>
  invoke<Playlist>('update_playlist', { id, patch })
/** To `index` among the ones it stands with: those kept, or those set aside. */
export const movePlaylist = (id: string, index: number) =>
  invoke<void>('move_playlist', { id, index })
/** Into the trash; its releases stay. Answers the trash entry's id. */
export const deletePlaylist = (id: string) => invoke<string>('delete_playlist', { id })
/** One gesture for all of them; answers how many were not in it yet. */
export const addToPlaylist = (playlistId: string, releaseIds: string[]) =>
  invoke<number>('add_to_playlist', { playlistId, releaseIds })
/** One gesture for all of them too; answers how many were in it. */
export const removeFromPlaylist = (playlistId: string, releaseIds: string[]) =>
  invoke<number>('remove_from_playlist', { playlistId, releaseIds })
/** Only in a playlist put in order by hand. */
export const moveInPlaylist = (playlistId: string, releaseId: string, index: number) =>
  invoke<void>('move_in_playlist', { playlistId, releaseId, index })
