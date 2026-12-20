/**
 * The month grid, as data.
 *
 * Dates here are ISO strings (`yyyy-mm-dd`) throughout, the same shape the
 * database stores and the date picker emits. They are never turned into a
 * `Date` and back for display: `new Date('2026-09-01')` is parsed as UTC and
 * comes back a day earlier for anyone west of Greenwich, which is exactly the
 * kind of bug that only shows up on someone else's machine.
 */

import type { Codec } from '@/components/ui/inline-field'

/** A month, identified the way it is addressed: year and 1-based month. */
export interface Month {
  year: number
  month: number
}

export interface Day {
  /** ISO date. */
  date: string
  /** Whether it belongs to the month being drawn, rather than a neighbour. */
  inMonth: boolean
}

function iso(year: number, month: number, day: number): string {
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`
}

/** A month written down, `YYYY-MM`. */
const WRITTEN = /^\d{4}-(0[1-9]|1[0-2])$/

/** Whether a day is only known to its month: `2026-11`, where a day would be
 *  `2026-11-05`. */
export const isMonthOnly = (value: string) => WRITTEN.test(value)

/**
 * A month as a person types it, written down: `2026-11`, `2026/11`, `11.2026`.
 * `null` for nothing typed, `undefined` for what is not a month.
 */
export function readMonth(text: string): string | null | undefined {
  const typed = text.trim()
  if (typed === '') return null
  const [, year, month] = /^(\d{4})[-./](\d{1,2})$/.exec(typed) ?? []
  const [, lastMonth, lastYear] = /^(\d{1,2})[-./](\d{4})$/.exec(typed) ?? []
  const read = `${year ?? lastYear ?? ''}-${(month ?? lastMonth ?? '').padStart(2, '0')}`
  return isMonthOnly(read) ? read : undefined
}

/** A month in a box: shown as it is kept, and refused when it is not one. */
export const monthCodec: Codec<string> = {
  parse: readMonth,
  format: (value) => value,
  mono: true,
}

/** The month a date falls in. */
export function monthOf(date: string): Month {
  const [year, month] = date.split('-').map(Number)
  return { year: year ?? 1970, month: month ?? 1 }
}

/** A month written down, `YYYY-MM`. */
export const monthKey = ({ year, month }: Month): string => iso(year, month, 1).slice(0, 7)

/** Step a month forward or back, rolling the year over. */
export function shiftMonth({ year, month }: Month, by: number): Month {
  // `month` is 1-based, so shift into 0-based, add, and come back.
  const total = year * 12 + (month - 1) + by
  return { year: Math.floor(total / 12), month: (total % 12) + 1 }
}

/** How many days a month has, leap years included. */
export function daysInMonth({ year, month }: Month): number {
  // Day 0 of the next month is the last day of this one.
  return new Date(year, month, 0).getDate()
}

/**
 * Every cell of the grid for a month, including the neighbours that fill out
 * the first and last weeks.
 *
 * Weeks start on Monday. That is not a preference: the two calendar screens
 * this replaces both showed a working week, and a release plan is read in
 * working weeks.
 */
export function monthGrid(target: Month): Day[] {
  const first = new Date(target.year, target.month - 1, 1)
  // `getDay()` is 0 for Sunday; shift so Monday is 0.
  const lead = (first.getDay() + 6) % 7

  const days: Day[] = []

  const previous = shiftMonth(target, -1)
  const previousLength = daysInMonth(previous)
  for (let i = lead; i > 0; i--) {
    days.push({ date: iso(previous.year, previous.month, previousLength - i + 1), inMonth: false })
  }

  const length = daysInMonth(target)
  for (let day = 1; day <= length; day++) {
    days.push({ date: iso(target.year, target.month, day), inMonth: true })
  }

  // Fill the last week out so the grid is rectangular; a ragged final row makes
  // the whole month look broken rather than finished.
  const next = shiftMonth(target, 1)
  let day = 1
  while (days.length % 7 !== 0) {
    days.push({ date: iso(next.year, next.month, day), inMonth: false })
    day += 1
  }

  return days
}

/** Today, as an ISO date in the local timezone. */
export function today(now: Date = new Date()): string {
  return iso(now.getFullYear(), now.getMonth() + 1, now.getDate())
}

/** Whether a value read back from storage is an ISO date, `YYYY-MM-DD`. */
export function isDay(value: unknown): value is string {
  return typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(value)
}

/** Group things carrying a date by that date. */
export function byDate<T>(
  items: readonly T[],
  dateOf: (item: T) => string | null,
): Map<string, T[]> {
  const grouped = new Map<string, T[]>()

  for (const item of items) {
    const date = dateOf(item)
    if (date === null) continue

    const slot = grouped.get(date)
    if (slot === undefined) grouped.set(date, [item])
    else slot.push(item)
  }

  return grouped
}

/** The ISO date `days` after `day` (before it, for a negative count). */
export function addDays(day: string, days: number): string {
  const [year, month, date] = day.split('-').map(Number) as [number, number, number]
  return new Date(Date.UTC(year, month - 1, date + days)).toISOString().slice(0, 10)
}

/**
 * The language a grid of days is drawn in, with the week starting on Monday
 * whatever the language would say, as `monthGrid` starts it: English alone
 * would otherwise start it on Sunday.
 */
export function mondayFirst(language: string): string {
  return `${language}-u-fw-mon`
}
