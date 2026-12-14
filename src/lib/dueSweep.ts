import { useCallback } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQueryClient } from '@tanstack/react-query'
import type { TFunction } from 'i18next'
import { markDueReleases } from '@/lib/api/studio'
import type { WentOut } from '@/lib/api/types'
import { tell, type Notice } from '@/lib/outward'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { JUMP } from '@/lib/trail'

/**
 * What went out by itself (v0.180, ADR 0099): a release booked on its
 * platform - the link it gave back kept on the release - is out there once
 * its moment comes, and is marked out here then, with nobody pressing
 * anything. The backend decides which; this refreshes what shows them and
 * says it, in the window or through the system.
 */
export function useDueSweep(): () => Promise<void> {
  const { t } = useTranslation()
  const client = useQueryClient()
  const navigate = useNavigate()

  return useCallback(async () => {
    const out = await markDueReleases()
    if (out.length === 0) return
    for (const queryKey of [...refresh.works, keys.journal]) {
      void client.invalidateQueries({ queryKey })
    }
    tell(wentOutNotice(out, t, (path) => navigate(path, { state: JUMP })))
  }, [client, navigate, t])
}

/** What the sweep says about the releases it marked out. */
export function wentOutNotice(
  out: readonly WentOut[],
  t: TFunction,
  go: (path: string) => unknown,
): Notice {
  const only = out.length === 1 ? out[0] : undefined
  if (only !== undefined) {
    return {
      title: t('outside.wentOut', { title: only.title }),
      open: { label: t('assistant.taskOpen'), run: () => go(`/works/${only.work_id}`) },
    }
  }
  return {
    title: t('outside.wentOutMany', { count: out.length }),
    body: out.map((one) => one.title).join(', '),
    open: { label: t('assistant.taskOpen'), run: () => go('/calendar') },
  }
}
