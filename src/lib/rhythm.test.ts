import { describe, expect, it } from 'vitest'
import type { UsualHour } from '@/lib/api/types'
import type { Weekday } from '@/lib/api/generated/Weekday'
import { clashes, usualTime, weekdayOf } from '@/lib/rhythm'
import sets from './usualHour.cases.json'

/** A day of the week in December 2026 - the 14th is a Monday. */
const DAY: Record<Weekday, string> = {
  mon: '2026-12-14',
  tue: '2026-12-15',
  wed: '2026-12-16',
  thu: '2026-12-17',
  fri: '2026-12-18',
  sat: '2026-12-19',
  sun: '2026-12-20',
}

describe('the usual hour of a kind on a day (v0.182)', () => {
  it('names the day of the week of a calendar day', () => {
    for (const [day, date] of Object.entries(DAY)) expect(weekdayOf(date)).toBe(day)
    expect(weekdayOf('2026-12-19T12:00:00Z')).toBe('sat')
    expect(weekdayOf('not a day')).toBeNull()
  })

  // The table the backend's `Rhythm::usual_time` is held to as well: the hour
  // the form offers is the hour the release goes out at.
  it.each(sets)('$about', ({ hours, cases }) => {
    for (const { kind, day, time } of cases) {
      expect(
        usualTime({ hours: hours as UsualHour[] }, kind, DAY[day as Weekday]),
        `${kind} on ${day}`,
      ).toBe(time)
    }
  })

  it('has no hour without a rhythm or a day', () => {
    expect(usualTime(null, 'song', DAY.mon)).toBeNull()
    expect(usualTime({ hours: [{ time: '12:00' }] }, 'song', '')).toBeNull()
  })

  it('finds a clash only where two rules could both be the most fitting', () => {
    const rule = (kind: string | undefined, days: Weekday[]): UsualHour => ({
      ...(kind === undefined ? {} : { kind }),
      ...(days.length === 0 ? {} : { days }),
      time: '10:00',
    })
    expect(clashes(rule('song', []), rule('song', []))).toBe(true)
    expect(clashes(rule(undefined, []), rule(undefined, []))).toBe(true)
    expect(clashes(rule('song', ['sat', 'tue']), rule('song', ['tue']))).toBe(true)
    expect(clashes(rule('song', []), rule('song', ['sat']))).toBe(false)
    expect(clashes(rule('song', ['sat']), rule('song', ['tue']))).toBe(false)
    expect(clashes(rule('song', []), rule('short', []))).toBe(false)
    expect(clashes(rule(undefined, ['sat']), rule('song', ['sat']))).toBe(false)
  })
})
