import type { TFunction } from 'i18next'
import type { Notice, NoticeGroup, NoticeSource, ProfileConfig } from '@/lib/api/types'
import { say } from '@/lib/useProfile'
import { UNSORTED_PATH } from '@/lib/playlistChecks'
import { destinationOf, sentence } from '@/features/journal/JournalFeed'

/** Every source of notices under what it asks for, in the order the settings
 *  list them. */
export const NOTICE_SOURCES: readonly {
  group: NoticeGroup
  sources: readonly NoticeSource[]
}[] = [
  {
    group: 'waiting',
    sources: ['comments', 'questions', 'proposals', 'canon', 'drafts', 'releases'],
  },
  { group: 'failed', sources: ['cloud', 'copies', 'budget', 'history'] },
  { group: 'news', sources: ['packs', 'updates', 'methods', 'builds', 'playlists', 'numbers'] },
]

export const isUnseen = (notice: Notice): boolean => notice.fresh > 0

/** What is new on each screen of the open space, by the screen's key: the
 *  numbers of the menu. */
export function freshByScreen(notices: readonly Notice[]): Map<string, number> {
  const found = new Map<string, number>()
  for (const notice of notices) {
    if (!notice.here || !isUnseen(notice)) continue
    found.set(notice.screen, (found.get(notice.screen) ?? 0) + notice.fresh)
  }
  return found
}

/** How many names a line gives before it says how many more there are. */
const NAMED = 2

/** What was proposed, in a phrase. A package for a work that is there is not a
 *  work proposed, though it is kept under the same name. */
export const proposedWords = (kind: string, workId: string | undefined, t: TFunction): string =>
  t(`assistant.proposed.${kind === 'work' && workId !== undefined ? 'package' : kind}`, {
    defaultValue: t('assistant.proposed.other'),
  })

/** The line's own words: what stands, and under it what it is about. */
export function noticeWords(
  notice: Notice,
  t: TFunction,
  config: ProfileConfig,
): { title: string; detail: string | null } {
  if (notice.entry !== undefined) {
    return { title: sentence(notice.entry, t, config), detail: null }
  }
  const title =
    notice.kind === undefined
      ? t(`notices.line.${notice.source}`, { count: notice.count })
      : notice.source !== 'proposals' && notice.source !== 'canon'
        ? t(`notices.news.${notice.source}.${notice.kind}`, { count: notice.count })
        : proposedWords(notice.kind, notice.work_id, t)
  if (notice.names.length === 0) return { title, detail: null }
  const list = notice.names
    .slice(0, NAMED)
    .map((name) => say(name))
    .join(', ')
  const more = notice.names.length - NAMED
  return { title, detail: more > 0 ? t('notices.andMore', { list, count: more }) : list }
}

/** The catalogue of packs, open over the styles. */
export const PACKS = 'packs'
const PACKS_PATH = `/styles?${PACKS}`

/** A proposal waiting for an answer: the only notice about one message. */
export const isProposal = (notice: Notice): boolean =>
  notice.message_id !== undefined && (notice.source === 'proposals' || notice.source === 'canon')

/** Where a notice is dealt with; null for one that has only its chat. */
export function noticeRoute(notice: Notice): string | null {
  // A proposal is gone through in the queue of them, whatever it is about
  // and whatever space it is in (v1.16).
  if (isProposal(notice)) return `/proposals/${notice.message_id}`
  switch (notice.source) {
    case 'comments':
      return '/comments'
    case 'canon':
      return '/canon'
    case 'drafts':
      return notice.card_id === undefined ? '/canon' : `/canon/${notice.card_id}`
    case 'cloud':
      return '/settings/files'
    case 'budget':
      return '/settings/assistant'
    case 'copies':
      return '/settings/data'
    case 'packs':
      return PACKS_PATH
    case 'updates':
      return notice.kind === 'app' ? '/settings/about' : '/settings/plugins'
    case 'methods':
      return `/settings/${notice.kind}`
    case 'playlists':
      return notice.kind === 'unsorted' ? UNSORTED_PATH : '/playlists'
    case 'builds':
      return notice.work_id === undefined ? '/catalogue' : `/works/${notice.work_id}`
    case 'numbers':
      return '/dashboard'
    case 'releases':
    case 'history':
      return (notice.entry && destinationOf(notice.entry)) ?? '/journal'
    // A question is answered in its chat: on the card's assistant tab, or -
    // about no work - in the drawer.
    case 'proposals':
    case 'questions':
      return notice.work_id === undefined ? null : `/works/${notice.work_id}/assistant`
  }
}
