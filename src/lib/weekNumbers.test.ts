import { describe, expect, it } from 'vitest'
import type { ScheduledRelease } from '@/lib/api/types'
import { weekNumbers } from '@/lib/weekNumbers'

type Read = [day: string, views: number, subscribers?: number]

function release(title: string, reads: Read[], out = '2026-08-01'): ScheduledRelease {
  const points = reads.map(([day, views, subscribers]) => ({
    read_at: `${day}T10:00:00Z`,
    views,
    ...(subscribers === undefined ? {} : { subscribers }),
  }))
  const last = points.pop()
  return {
    id: title,
    work_title: title,
    released_at: out,
    meta: { analytics: { ...last, history: points } },
  } as unknown as ScheduledRelease
}

describe('the week in numbers (v1.19)', () => {
  it('is the difference of two readings a week apart, against the week before', () => {
    const week = weekNumbers([
      release('Lanterns', [
        ['2026-09-01', 100],
        ['2026-09-08', 200, 4],
        ['2026-09-15', 320, 10],
      ]),
      release('Harbour', [
        ['2026-09-01', 50],
        ['2026-09-08', 50],
        ['2026-09-15', 80],
      ]),
    ])
    expect(week).toMatchObject({ day: '2026-09-15', views: 150, change: 0.5, subscribers: 6 })
    expect(week?.best).toMatchObject({ release: { work_title: 'Lanterns' }, views: 120 })
  })

  it('counts a release that went out inside the week from nothing', () => {
    const week = weekNumbers([release('New', [['2026-09-15', 40]], '2026-09-12')])
    expect(week).toMatchObject({ views: 40, change: null })
  })

  it('leaves out a release nobody read a week ago, and says nothing with none left', () => {
    const lone = release('Old', [['2026-09-15', 9000]])
    expect(weekNumbers([lone])).toBeNull()
    expect(
      weekNumbers([
        lone,
        release('Read', [
          ['2026-09-09', 10],
          ['2026-09-15', 15],
        ]),
      ]),
    ).toMatchObject({ views: 5 })
    expect(weekNumbers([])).toBeNull()
  })

  it('does not call it growth when the week before misses a release', () => {
    const week = weekNumbers([
      release('A', [
        ['2026-09-01', 0],
        ['2026-09-08', 10],
        ['2026-09-15', 20],
      ]),
      release('B', [
        ['2026-09-08', 100],
        ['2026-09-15', 200],
      ]),
    ])
    expect(week).toMatchObject({ views: 110, change: null })
  })
})
