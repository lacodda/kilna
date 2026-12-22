import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQueryClient } from '@tanstack/react-query'
import { listen } from '@tauri-apps/api/event'
import type { TFunction } from 'i18next'
import { takeBackgroundNews } from '@/lib/api/background'
import type { BackgroundNews, HeardComment, WentOut } from '@/lib/api/types'
import { useOffload } from '@/lib/autoOffload'
import { humanError } from '@/lib/errors'
import { notify, tell, type Notice } from '@/lib/outward'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { JUMP } from '@/lib/trail'
import { useProfile } from '@/lib/useProfile'
import { tomorrowNotice } from '@/lib/weekSweep'
import { useOpenSpaceAt } from '@/features/spaces/useOpenSpace'

/**
 * What kilna did by itself, said (v1.13, ADR 0170).
 *
 * The backend looks round every space of this machine - what went out by
 * itself, the week ahead, the rules for the cloud - and leaves what came of it
 * to be taken; the words, and the choice between a toast and a notification,
 * are the page's. Taken at mount as well as on the event: the first look is
 * made while the page is still loading.
 */
export function useBackgroundNews(): void {
  const { t } = useTranslation()
  const client = useQueryClient()
  const navigate = useNavigate()
  const { config } = useProfile()
  const enter = useOpenSpaceAt()
  const offload = useOffload()

  const take = async () => {
    for (const { here, space, space_id, news } of await takeBackgroundNews()) {
      const go = (path: string) =>
        here ? navigate(path, { state: JUMP }) : enter.mutate({ id: space_id, route: path })
      // Another space's news names it first: a title alone would be looked
      // for in the one on the screen.
      const announce = (notice: Notice) =>
        tell(here ? notice : { ...notice, title: `${space}: ${notice.title}` })
      switch (news.kind) {
        case 'day':
          void client.invalidateQueries()
          break
        case 'wentOut':
          if (here) {
            for (const queryKey of [...refresh.works, keys.journal]) {
              void client.invalidateQueries({ queryKey })
            }
          }
          announce(wentOutNotice(news.works, t, go))
          break
        case 'unready':
          if (here) void client.invalidateQueries({ queryKey: keys.journal })
          if (news.tomorrow.length > 0) {
            // What is missing is said in the words of the space's own
            // profile, which is not the one at hand elsewhere.
            const { body, ...bare } = tomorrowNotice(news.tomorrow, config, t, go)
            announce(here ? { ...bare, body } : bare)
          }
          break
        case 'comments':
          if (here) {
            for (const queryKey of refresh.comment) void client.invalidateQueries({ queryKey })
          }
          if (news.latest !== null) {
            announce(heardNotice(news.waiting, news.latest, t, go))
          }
          break
        case 'pinned':
          if (here) {
            for (const queryKey of refresh.works) void client.invalidateQueries({ queryKey })
          }
          announce({
            title: t('outside.pinned', { count: news.works.length }),
            body: news.works.map((one) => one.title).join(', '),
            open: {
              label: t('assistant.taskOpen'),
              run: () => go(`/works/${news.works[0]!.work_id}`),
            },
            // Up, and still to be pinned by hand, on its own page.
            picture: news.works[0]!.picture,
            link: news.works.length === 1 ? news.works[0]!.url : null,
            waits: true,
          })
          break
        case 'offload':
          if (here) void offload()
          break
        case 'stayed':
          notify({ title: t('outside.stayed'), body: t('outside.stayedHint'), asked: true })
          break
        case 'failed':
          announce({
            title: t(FAILED[news.chore]),
            body: humanError(news.cause),
            warn: true,
          })
      }
    }
  }

  const latest = useRef(take)
  useEffect(() => {
    latest.current = take
  })
  useEffect(() => {
    const hear = () => {
      latest.current().catch(() => undefined)
    }
    const stop = listen('app:background-news', hear)
    void stop.then(hear)
    return () => {
      void stop.then((unlisten) => unlisten())
    }
  }, [])
}

type Chore = Extract<BackgroundNews['news'], { kind: 'failed' }>['chore']
const FAILED = {
  due: 'toast.dueFailed',
  week: 'toast.sweepFailed',
  comments: 'outside.commentsFailed',
  pins: 'outside.pinsFailed',
} as const satisfies Record<Chore, string>

/**
 * What is said of the comments that came in (v1.15): the one there is, in the
 * viewer's own words with the answer a button away, or how many there are and
 * the latest of them.
 */
export function heardNotice(
  waiting: number,
  latest: HeardComment,
  t: TFunction,
  go: (path: string) => unknown,
): Notice {
  const author = latest.author ?? t('outside.someone')
  const only = waiting === 1
  return {
    title: only
      ? latest.title === null
        ? t('outside.comment', { author })
        : t('outside.commentOn', { author, title: latest.title })
      : t('outside.comments', { count: waiting }),
    body: only ? latest.body : `${author}: ${latest.body}`,
    open: {
      label: t('outside.reply'),
      run: () => go(only ? `/comments/${latest.id}` : '/comments'),
    },
    picture: latest.picture,
    link: only ? latest.url : null,
    waits: true,
  }
}

/**
 * What is said of the releases marked out by themselves (v0.180, ADR 0099):
 * one booked on its platform - the link it gave back kept on the release - is
 * out there once its moment comes, with nobody pressing anything.
 */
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
      picture: only.picture,
      link: only.url,
    }
  }
  return {
    title: t('outside.wentOutMany', { count: out.length }),
    body: out.map((one) => one.title).join(', '),
    open: { label: t('assistant.taskOpen'), run: () => go('/calendar') },
  }
}
