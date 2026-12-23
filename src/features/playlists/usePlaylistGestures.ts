import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import {
  addToPlaylist,
  deletePlaylist,
  movePlaylist,
  removeFromPlaylist,
  updatePlaylist,
} from '@/lib/api/playlists'
import type { Playlist, PlaylistPatch } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { announceDeleted } from '@/lib/trash'

type Named = Pick<Playlist, 'id' | 'title'>

/**
 * The writes that change a playlist or what stands in it, the same at every
 * door that makes them: the list, an open playlist, a release's card.
 */
export function usePlaylistGestures() {
  const { t } = useTranslation()
  const client = useQueryClient()

  /** Put releases in a playlist; the ones already there are passed over. */
  const add = useAppMutation({
    mutationFn: ({ playlist, releaseIds }: { playlist: Named; releaseIds: string[] }) =>
      addToPlaylist(playlist.id, releaseIds),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
    onSuccess: (count, { playlist }) => {
      if (count === 0) {
        say.info(t('playlists.allThere', { title: playlist.title }))
        return
      }
      announceEdited({
        client,
        message: t('playlists.added', { count, title: playlist.title }),
        refresh: refresh.playlist,
      })
    },
  })

  /** Take releases out; each stays planned, or out, as it was. */
  const remove = useAppMutation({
    mutationFn: ({ playlist, releaseIds }: { playlist: Named; releaseIds: string[] }) =>
      removeFromPlaylist(playlist.id, releaseIds),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
    onSuccess: (count, { playlist }) =>
      announceEdited({
        client,
        message: t('playlists.removed', { count, title: playlist.title }),
        refresh: refresh.playlist,
      }),
  })

  const edit = useAppMutation({
    mutationFn: ({ id, patch }: { id: string; patch: PlaylistPatch }) => updatePlaylist(id, patch),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
  })

  /** Set a playlist aside, or keep it again. */
  const setAside = (playlist: Named, aside: boolean) =>
    edit.mutate(
      { id: playlist.id, patch: { aside } },
      {
        onSuccess: () =>
          announceEdited({
            client,
            message: t(aside ? 'playlists.putAside' : 'playlists.keptAgain', {
              title: playlist.title,
            }),
            refresh: refresh.playlist,
          }),
      },
    )

  /** Have each release stand in one playlist of a topic, or in as many as it
   *  goes in: said on any of them, it is said of the topic (v1.24). */
  const askOne = (playlist: Named, topic: string, one: boolean) =>
    edit.mutate(
      { id: playlist.id, patch: { one_of_topic: one } },
      {
        onSuccess: () =>
          announceEdited({
            client,
            message: t(one ? 'playlists.nowOne' : 'playlists.nowAny', { topic }),
            refresh: refresh.playlist,
          }),
      },
    )

  const move = useAppMutation({
    mutationFn: ({ id, index }: { id: string; index: number }) => movePlaylist(id, index),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
  })

  const discard = useAppMutation({
    mutationFn: (playlist: Named) => deletePlaylist(playlist.id),
    failure: 'toast.playlistSaveFailed',
    onSuccess: (deletionId, playlist) =>
      announceDeleted({
        client,
        deletionId,
        message: t('playlists.deleted', { title: playlist.title }),
        refresh: refresh.playlist,
      }),
  })

  return { add, remove, edit, setAside, askOne, move, discard }
}
