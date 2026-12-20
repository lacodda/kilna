import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import {
  readChannelPlaylists,
  setChannelPlaylists,
  takeChannelPlaylists,
} from '@/lib/api/playlists'
import type { ChannelRun, PlaylistApart, PlaylistSettled } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import type { Publisher } from '@/lib/publishers'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { usePluginRun } from '@/features/work/tabs/build/usePluginRun'

/** A playlist and what of it is settled. */
export interface Asked {
  one: PlaylistApart
  asked: PlaylistSettled
}

/**
 * The three things done about the channel's playlists: reading them, having
 * the plugin bring them to what stands here, and writing what stands there
 * here. The first two ask the platform and are followed as a plugin's run;
 * the last is an edit like any other, with its undo.
 */
export function useChannel({ executable, service }: Publisher) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const { running, follow, stop } = usePluginRun()
  const [done, setDone] = useState<ChannelRun | null>(null)
  // Whether the last run read the channel or changed it: what it left is
  // "not read" of the one and "not done" of the other.
  const [changed, setChanged] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const start = () => {
    setDone(null)
    setFailure(null)
  }
  const asksThere = {
    refresh: [...refresh.playlist, keys.pluginQuotas],
    onSuccess: setDone,
    onError: setFailure,
  }

  const read = useAppMutation({
    ...asksThere,
    mutationFn: () => {
      start()
      setChanged(false)
      return follow((run) => readChannelPlaylists(executable, run))
    },
  })
  const push = useAppMutation({
    ...asksThere,
    mutationFn: (all: Asked[]) => {
      start()
      setChanged(true)
      const asked = all.map((one) => one.asked)
      return follow((run) => setChannelPlaylists(executable, asked, run))
    },
  })
  const take = useAppMutation({
    mutationFn: (all: Asked[]) =>
      takeChannelPlaylists(
        executable,
        all.map((one) => one.asked),
      ),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
    onSuccess: (count) =>
      announceEdited({
        client,
        message: t('playlists.channel.taken', { count, service }),
        refresh: refresh.playlist,
      }),
  })

  return {
    running,
    stop,
    done,
    changed,
    failure,
    busy: read.isPending || push.isPending || take.isPending,
    read: () => read.mutate(),
    push: (all: Asked[]) => push.mutate(all),
    take: (all: Asked[]) => take.mutate(all),
  }
}
