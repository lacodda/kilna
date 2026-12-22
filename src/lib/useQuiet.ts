import { BellOff } from 'lucide-react'
import { useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { Need, Workspace } from '@/lib/api/types'
import { setQuiet } from '@/lib/api/workspace'
import { announceEdited } from '@/lib/edited'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { needKey, sayNeed, type NeedOwner } from '@/lib/readiness'
import { labelOf, useProfile } from '@/lib/useProfile'

/** What a kind of work is, or is no longer, reminded of. */
interface Asked {
  need: Need
  /** The release the need was read on, for its words. */
  owner: NeedOwner
  quiet: boolean
}

/**
 * Stop reminding of a need, or start again (v0.268): one edit of the profile,
 * said with its undo, for every work of the kind. Pressed on a warning and in
 * Settings - the same gesture, so what one silences the other shows.
 */
export function useQuiet() {
  const { t } = useTranslation()
  const { config } = useProfile()
  const client = useQueryClient()
  // Everything a reminder is drawn from: the readiness the calendar carries,
  // the bell, and the profile the setting is read off.
  const areas = [...refresh.profile, ...refresh.release, keys.journal]
  return useAppMutation({
    mutationFn: ({ need, owner, quiet }: Asked) => setQuiet(owner.work_kind, need, quiet),
    failure: 'toast.profileSaveFailed',
    onSuccess: (saved, { need, owner, quiet }) => {
      // In place at once, so a box does not flick back for a round trip.
      client.setQueryData<Workspace>(keys.workspace, (current) =>
        current?.profile?.id === saved.id ? { ...current, profile: saved } : current,
      )
      announceEdited({
        client,
        message: t(quiet ? 'quiet.off' : 'quiet.on', {
          need: sayNeed(need, config, owner, t, 'name'),
          kind: labelOf(config.work_kinds, owner.work_kind),
        }),
        refresh: areas,
      })
    },
  })
}

/** The same gesture as entries of a menu, one for each need still missing. */
export function useQuietActions() {
  const { t } = useTranslation()
  const { config } = useProfile()
  const { mutate } = useQuiet()
  return (gaps: readonly Need[], owner: NeedOwner) =>
    gaps.map((need) => ({
      key: `quiet:${needKey(need)}`,
      icon: BellOff,
      label: t('quiet.ofNeed', {
        need: sayNeed(need, config, owner, t, 'name'),
        kind: labelOf(config.work_kinds, owner.work_kind),
      }),
      onSelect: () => mutate({ need, owner, quiet: true }),
    }))
}
