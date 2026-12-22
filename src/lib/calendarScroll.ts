import { useSyncExternalStore } from 'react'

/**
 * What the wheel does over the month (v1.1): turns it whole, one month at a
 * time - the month stays the thing on screen - or draws the weeks on as one
 * ribbon with no edge between months, for a plan that runs across the turn of
 * one. A standing choice of this window, like the density, and not the
 * space's: it is about a hand on a wheel, not about a plan.
 */
export type CalendarScroll = 'month' | 'ribbon'

const STORAGE_KEY = 'kilna.calendar.scroll'
export const CALENDAR_SCROLLS: readonly CalendarScroll[] = ['month', 'ribbon']

function stored(): CalendarScroll {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'ribbon' ? 'ribbon' : 'month'
  } catch {
    return 'month'
  }
}

const CHANGED = 'kilna:calendar-scroll'

function subscribe(onChange: () => void): () => void {
  window.addEventListener(CHANGED, onChange)
  return () => window.removeEventListener(CHANGED, onChange)
}

export function useCalendarScroll(): {
  scroll: CalendarScroll
  setScroll: (scroll: CalendarScroll) => void
} {
  const scroll = useSyncExternalStore(subscribe, stored, (): CalendarScroll => 'month')

  const setScroll = (next: CalendarScroll) => {
    try {
      localStorage.setItem(STORAGE_KEY, next)
    } catch {
      // Storage refused: the calendar keeps turning by months.
    }
    window.dispatchEvent(new Event(CHANGED))
  }

  return { scroll, setScroll }
}
