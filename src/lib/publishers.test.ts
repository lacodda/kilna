import { describe, expect, it } from 'vitest'
import type { Plugin, ProfileConfig, ScheduledRelease } from '@/lib/api/types'
import { publisherOf, publishersOf, queueOf, stoppedBy } from './publishers'

const config = {
  work_kinds: [
    {
      key: 'video',
      release_kinds: [
        { key: 'clip', publisher: 'kilna-plugin-tube' },
        { key: 'stream', publisher: 'kilna-plugin-gone' },
        { key: 'shop' },
      ],
    },
    { key: 'song', release_kinds: [{ key: 'short', publisher: 'kilna-plugin-tube' }] },
  ],
} as unknown as ProfileConfig

const plugin = (executable: string, more: Partial<Plugin> = {}) =>
  ({
    executable,
    usable: true,
    enabled: true,
    manifest: { publish: { service: 'Tube', offers: ['check', 'links'] } },
    ...more,
  }) as unknown as Plugin

const on = (id: string, day: string | null, more: Partial<ScheduledRelease> = {}) =>
  ({
    id,
    work_kind: 'video',
    kind: 'clip',
    status: 'planned',
    scheduled_at: day,
    scheduled_time: null,
    url: null,
    ...more,
  }) as ScheduledRelease

const december = { from: '2026-12-01', to: '2026-12-31' }

describe('the plugins releases go out through', () => {
  it('are the ones the doors name that are here, put out and run - each once', () => {
    const found = publishersOf(config, [
      plugin('kilna-plugin-tube'),
      plugin('kilna-plugin-gone', { enabled: false }),
    ])
    expect(found).toEqual([
      { executable: 'kilna-plugin-tube', service: 'Tube', offers: ['check', 'links'] },
    ])
  })

  it('leaves out a plugin that puts nothing out', () => {
    const plain = plugin('kilna-plugin-tube', { manifest: {} } as Partial<Plugin>)
    expect(publishersOf(config, [plain])).toEqual([])
  })

  it('names a release by its door, and none for one put out by hand', () => {
    expect(publisherOf(config, on('a', null))).toBe('kilna-plugin-tube')
    expect(publisherOf(config, on('b', null, { kind: 'shop' }))).toBeNull()
    expect(publisherOf(config, on('c', null, { work_kind: 'poem' }))).toBeNull()
  })
})

describe('what a queue through a plugin takes', () => {
  it('is the period from today on, in the order it goes out', () => {
    const slots = [
      on('later', '2026-12-20', { scheduled_time: '18:00' }),
      on('earlier that day', '2026-12-20', { scheduled_time: '09:00' }),
      on('today', '2026-12-18'),
      on('yesterday', '2026-12-17'),
      on('next month', '2027-01-02'),
      on('no day', null),
    ]
    const ids = queueOf(slots, december, '2026-12-18', 'kilna-plugin-tube', config).map(
      (one) => one.id,
    )
    expect(ids).toEqual(['today', 'earlier that day', 'later'])
  })

  it('leaves out what is out, booked already, or goes another way', () => {
    const slots = [
      on('out', '2026-12-20', { status: 'released' }),
      on('booked', '2026-12-20', { url: 'https://tube.example/v1' }),
      on('by hand', '2026-12-20', { kind: 'shop' }),
      on('elsewhere', '2026-12-20', { kind: 'stream' }),
      on('short', '2026-12-20', { work_kind: 'song', kind: 'short' }),
      on('waiting', '2026-12-20'),
    ]
    const ids = queueOf(slots, december, '2026-12-18', 'kilna-plugin-tube', config).map(
      (one) => one.id,
    )
    expect(ids).toEqual(['short', 'waiting'])
  })
})

describe('a plugin that stopped', () => {
  const refused = (code: string) => ({
    kind: 'refused',
    message: 'spent',
    code,
    params: { message: 'The allowance is spent until 08:00.' },
  })

  it('is told by why it stopped, in its own words', () => {
    expect(stoppedBy(refused('plugin.quotaSpent'))).toBe('The allowance is spent until 08:00.')
    expect(stoppedBy(refused('plugin.signedOut'))).toBe('The allowance is spent until 08:00.')
  })

  it('is not any other failure', () => {
    expect(stoppedBy(refused('plugin.reported'))).toBeNull()
    expect(stoppedBy(refused('plugin.cancelled'))).toBeNull()
    expect(stoppedBy(new Error('boom'))).toBeNull()
  })
})
