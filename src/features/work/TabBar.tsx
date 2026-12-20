import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { NavLink, useLocation } from 'react-router'
import type { Tab, TabCount } from '@/features/work/tabs'
import { cn } from '@/lib/utils'
import { FADE, SideStrip } from '@/components/SideStrip'

interface Props {
  workId: string
  /** The tabs this work draws, in order (`tabsOf`). */
  tabs: readonly Tab[]
  /** The number beside each tab that has something in it (`tabCounts`). */
  counts?: Partial<Record<Tab, TabCount>>
}

/**
 * The card's tabs, as links.
 *
 * Each tab is its own URL, so a tab can be linked to from a note, a journal
 * entry or a chat — the same reason the open work became `/works/:id` in
 * v0.11. That is also why this is not the design system's Tabs: those switch
 * panels inside one page, and a tab here is an address. A tab is changed in
 * place, though, not added to the history (v0.194): walking Versions, Files,
 * Versions, Files took four presses of back to leave the work.
 *
 * Twelve tabs do not fit every window, so the strip scrolls sideways and says
 * where it goes on (`SideStrip`).
 */
export function TabBar({ workId, tabs, counts = {} }: Props) {
  const { t } = useTranslation()
  const strip = useRef<HTMLElement>(null)
  const { pathname } = useLocation()

  // The open tab is brought into view when the address changes: a card
  // opened on its History from a journal line would otherwise show a strip
  // with nothing lit, the lit tab being past the edge. Scrolled by hand
  // rather than with `scrollIntoView`, which also scrolls every clipping box
  // around the strip that can be, and clear of the fade at either end.
  useEffect(() => {
    const element = strip.current
    if (element === null) return
    const open = element.querySelector<HTMLElement>('[aria-current="page"]')
    if (open === null) return
    const bounds = element.getBoundingClientRect()
    const tab = open.getBoundingClientRect()
    if (tab.left < bounds.left) element.scrollLeft -= bounds.left - tab.left + FADE
    else if (tab.right > bounds.right) element.scrollLeft += tab.right - bounds.right + FADE
  }, [pathname])

  return (
    <SideStrip
      label={t('card.tabs')}
      backLabel={t('card.tabsBack')}
      moreLabel={t('card.tabsMore')}
      stripRef={strip}
      className="flex-1"
      rowClassName="gap-px px-2 pt-1.75"
      edgeClassName="mt-1.75"
    >
      {tabs.map((tab) => {
        const count = counts[tab]
        return (
          <NavLink
            key={tab}
            to={`/works/${workId}/${tab}`}
            replace
            className={({ isActive }) =>
              cn(
                'flex shrink-0 items-center gap-1.5 rounded-t-sm border-b-2 border-transparent px-2.5 py-1.75 text-sm whitespace-nowrap text-dim no-underline transition-colors hover:text-text',
                'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent',
                isActive && 'border-accent font-semibold text-text forced-selected',
              )
            }
          >
            {t(`card.tab.${tab satisfies Tab}`)}
            {count !== undefined && (
              <span
                title={
                  count.waiting ? t('comments.waitingCount', { count: count.value }) : undefined
                }
                className={cn(
                  'rounded-full border px-1.25 font-mono text-2xs tabular-nums',
                  count.waiting
                    ? 'border-transparent bg-accent-soft font-semibold text-accent-2'
                    : 'border-line text-faint',
                )}
              >
                {count.value}
              </span>
            )}
          </NavLink>
        )
      })}
    </SideStrip>
  )
}
