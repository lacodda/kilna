import { today } from '@/lib/month'

/**
 * A stretch of the calendar as its dates are written: `2024`, `2024-03` or
 * `2024-03-15`. A day lies in it when the day is written with it in front -
 * which is all a period has to be for narrowing a list (v0.235).
 */
const PERIOD = /^\d{4}(-(0[1-9]|1[0-2])(-(0[1-9]|[12]\d|3[01]))?)?$/

/** A period as a person types it: `2024-03`, `03.2024`, `15.03.2024`, `2024`.
 *  `undefined` for what is not one. */
export function readPeriod(text: string): string | undefined {
  const parts = text.trim().split(/[-./]/)
  // The year stands at one end: first as a date is written down, last as it
  // is said.
  const ordered = parts[0]?.length === 4 ? parts : parts.reverse()
  const read = ordered.map((part, at) => (at === 0 ? part : part.padStart(2, '0'))).join('-')
  return PERIOD.test(read) ? read : undefined
}

/** Whether a day lies in a period. */
export function inPeriod(day: string, period: string): boolean {
  return day === period || day.startsWith(`${period}-`)
}

/** The day a moment fell on, where the window is; a day as it came. */
export function dayOfStamp(stamp: string): string {
  if (stamp.length <= 10) return stamp
  const at = new Date(stamp)
  return Number.isNaN(at.getTime()) ? stamp.slice(0, 10) : today(at)
}

/** The months some days fall in with how many of the lists fall in each, the
 *  newest first. A list is counted once a month, however many of its days do. */
export function monthsOf(lists: readonly (readonly string[])[]): [month: string, count: number][] {
  const counts = new Map<string, number>()
  for (const days of lists) {
    for (const month of new Set(days.map((day) => day.slice(0, 7)))) {
      counts.set(month, (counts.get(month) ?? 0) + 1)
    }
  }
  return [...counts].sort(([a], [b]) => b.localeCompare(a))
}
