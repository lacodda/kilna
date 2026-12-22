import type { ScheduledRelease } from '@/lib/api/types'
import { addDays } from '@/lib/month'
import { daysBetween } from '@/lib/readiness'

/*
 * What a week brought (v1.19), read off the numbers the releases keep: each
 * has its latest reading and the ones before it (ADR 0100), every one a total
 * since the day it went out. A week is the difference of two readings.
 *
 * Nothing is filled in. A release whose numbers were not read around the start
 * of the week is left out rather than given an average: a guess among sums
 * looks like a number.
 */

/** How far from the day asked for a reading may stand and still answer. */
const NEAR_DAYS = 2

interface Reading {
  day: string
  values: Record<string, unknown>
}

export interface WeekNumbers {
  /** The day of the last reading: the week ends on it. */
  day: string
  views: number
  /** By how much more or less than the week before, as a share of it; null
   *  when that week cannot be read, or brought nothing. */
  change: number | null
  /** Null where no reading says it. */
  subscribers: number | null
  /** The release that was watched the most. */
  best: { release: ScheduledRelease; views: number } | null
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function readingsOf(release: ScheduledRelease): Reading[] {
  const kept: unknown = release.meta.analytics
  if (!isRecord(kept)) return []
  const before: unknown[] = Array.isArray(kept.history) ? kept.history : []
  return [...before, kept].flatMap((one) =>
    isRecord(one) && typeof one.read_at === 'string'
      ? [{ day: one.read_at.slice(0, 10), values: one }]
      : [],
  )
}

/** The total of `key` on `day`; null when nobody read it around then. Before
 *  the release went out it is nothing at all. */
function totalOn(
  release: ScheduledRelease,
  readings: readonly Reading[],
  key: string,
  day: string,
): number | null {
  let near: { off: number; value: number } | null = null
  for (const reading of readings) {
    const value = reading.values[key]
    const off = Math.abs(daysBetween(reading.day, day))
    if (typeof value !== 'number' || off > NEAR_DAYS) continue
    if (near === null || off < near.off) near = { off, value }
  }
  if (near !== null) return near.value
  return release.released_at !== null && release.released_at.slice(0, 10) >= day ? 0 : null
}

/** The week that ends on the last reading, or null when no two readings stand
 *  a week apart. */
export function weekNumbers(calendar: readonly ScheduledRelease[]): WeekNumbers | null {
  const read = calendar
    .map((release) => ({ release, readings: readingsOf(release) }))
    .filter(({ readings }) => readings.length > 0)
  const day = read
    .flatMap(({ readings }) => readings.map((reading) => reading.day))
    .reduce<string | null>((last, one) => (last === null || one > last ? one : last), null)
  if (day === null) return null

  const gained = (key: string, end: string) =>
    read.flatMap(({ release, readings }) => {
      const now = totalOn(release, readings, key, end)
      const then = totalOn(release, readings, key, addDays(end, -7))
      return now === null || then === null ? [] : [{ release, views: now - then }]
    })
  const sum = (rows: readonly { views: number }[]) =>
    rows.reduce((total, row) => total + row.views, 0)

  const watched = gained('views', day)
  if (watched.length === 0) return null
  const views = sum(watched)
  // Held against the week before only when every release of this one can be
  // read there too: fewer of them would make any week look like growth.
  const before = gained('views', addDays(day, -7))
  const earlier = before.length >= watched.length ? sum(before) : 0
  const followed = gained('subscribers', day)
  const best = watched.reduce((top, row) => (row.views > top.views ? row : top))
  return {
    day,
    views,
    change: earlier > 0 ? (views - earlier) / earlier : null,
    subscribers: followed.length === 0 ? null : sum(followed),
    best: best.views > 0 ? best : null,
  }
}
