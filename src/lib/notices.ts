import type { TFunction } from 'i18next'
import type { Notice, NoticeSource, ProfileConfig } from '@/lib/api/types'
import { destinationOf, sentence } from '@/features/journal/JournalFeed'

/** Every source of notices, in the order the settings list them. */
export const NOTICE_SOURCES: readonly NoticeSource[] = [
  'comments',
  'questions',
  'proposals',
  'canon',
  'drafts',
  'releases',
  'cloud',
  'budget',
  'history',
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
      : t(`assistant.proposed.${notice.kind}`, { defaultValue: t('assistant.proposed.other') })
  if (notice.names.length === 0) return { title, detail: null }
  const list = notice.names.slice(0, NAMED).join(', ')
  const more = notice.names.length - NAMED
  return { title, detail: more > 0 ? t('notices.andMore', { list, count: more }) : list }
}

/** Where a notice is dealt with; null for one that has only its chat. */
export function noticeRoute(notice: Notice): string | null {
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
    case 'releases':
    case 'history':
      return (notice.entry && destinationOf(notice.entry)) ?? '/journal'
    // A comment or a reply is kept where comments are read, with the fields
    // open to correction first; what is proposed for a work, on the card's
    // assistant tab. The rest - a style's words, a phrase - has no screen of
    // its own to be answered on, so the chat itself opens in the drawer.
    case 'proposals':
    case 'questions':
      if (notice.kind === 'comment' || notice.kind === 'reply') return '/comments'
      return notice.work_id === undefined ? null : `/works/${notice.work_id}/assistant`
  }
}
