import { invoke } from '@tauri-apps/api/core'
import i18n from '@/i18n'
import { today } from '@/lib/month'
import type {
  ChannelApart,
  ChannelRun,
  NewPlaylist,
  Playlist,
  PlaylistDesired,
  PlaylistItem,
  PlaylistPatch,
  PlaylistSettled,
  PlaylistView,
  UnsortedRelease,
} from '@/lib/api/types'

// Playlists: what a channel gathers its releases into (ADR 0146).

/** Every playlist in the owner's order, each with what is in it and what is
 *  to be put right about it today. */
export const listPlaylists = () => invoke<PlaylistView[]>('list_playlists', { today: today() })
/** The releases that can stand in one, the latest first. */
export const listPlaylistReleases = () => invoke<PlaylistItem[]>('list_playlist_releases')
/** What is left to sort (v0.252): in no playlist by subject, or not in the one
 *  a topic asks for (v1.24). */
export const listUnsortedReleases = () => invoke<UnsortedRelease[]>('list_unsorted_releases')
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

// Against the channel's own (v0.253, ADR 0148).

/** Where the playlists differ from each channel read so far, as of its last
 *  reading: one answer per plugin that read its channel. */
export const listChannelPlaylists = () => invoke<ChannelApart[]>('list_channel_playlists')
/** Read the channel's playlists through a plugin, and keep the reading. */
export const readChannelPlaylists = (executable: string, run: string) =>
  invoke<ChannelRun>('read_channel_playlists', {
    executable,
    today: today(),
    run,
    language: i18n.language,
  })
/** Have the plugin bring the channel to what stands here, as far as `asked`
 *  goes. */
export const setChannelPlaylists = (executable: string, asked: PlaylistSettled[], run: string) =>
  invoke<ChannelRun>('set_channel_playlists', {
    executable,
    asked,
    today: today(),
    run,
    language: i18n.language,
  })
/** Put playlists back there as they stood before `setChannelPlaylists`: what it
 *  answered under `before` (v1.9.2). */
export const restoreChannelPlaylists = (
  executable: string,
  before: PlaylistDesired[],
  run: string,
) =>
  invoke<ChannelRun>('restore_channel_playlists', {
    executable,
    before,
    today: today(),
    run,
    language: i18n.language,
  })
/** Write what stands on the channel here, as one gesture; answers how many
 *  playlists were written. */
export const takeChannelPlaylists = (executable: string, asked: PlaylistSettled[]) =>
  invoke<number>('take_channel_playlists', { executable, asked })
