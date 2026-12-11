import { describe, expect, it } from 'vitest'
import type { ScheduledRelease } from '@/lib/api/types'
import { comingOut } from './comingOut'

const on = (work: string, day: string | null, more: Partial<ScheduledRelease> = {}) =>
  ({
    work_id: work,
    status: 'planned',
    scheduled_at: day,
    url: null,
    ...more,
  }) as ScheduledRelease

describe('what the coming days put out', () => {
  it('is two weeks from today, in the order it goes out', () => {
    const slots = [
      on('later', '2026-09-28'),
      on('too late', '2026-09-29'),
      on('today', '2026-09-15'),
      on('yesterday', '2026-09-14'),
      on('no day', null),
    ]
    expect(comingOut(slots, '2026-09-15')).toEqual(['today', 'later'])
  })

  it('leaves out what is out, and what its platform already holds', () => {
    const slots = [
      on('out', '2026-09-16', { status: 'released' }),
      on('booked', '2026-09-16', { url: 'https://vid.example/a1' }),
      on('waiting', '2026-09-16'),
    ]
    expect(comingOut(slots, '2026-09-15')).toEqual(['waiting'])
  })
})
