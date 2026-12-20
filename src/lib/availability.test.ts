import { describe, expect, it } from 'vitest'
import type { TFunction } from 'i18next'
import { closingOf, sayClosing } from '@/lib/availability'

const t = ((key: string, values: Record<string, string>) => `${key} ${values.date}`) as TFunction

describe('who can still see a release', () => {
  it('is asked only of one that went out', () => {
    const availability = { state: 'private', since: '2026-09-10' } as const
    expect(closingOf({ status: 'released', availability })).toBe(availability)
    expect(closingOf({ status: 'planned', availability })).toBeNull()
    expect(closingOf({ status: 'released', availability: null })).toBeNull()
  })

  it('is said with its reason, when it has one', () => {
    expect(sayClosing({ state: 'deleted', since: '2020-09-10' }, t)).toBe(
      'availability.since.deleted Sep 10, 2020',
    )
    expect(sayClosing({ state: 'private', since: '2020-09-10', reason: 'Mixed anew' }, t)).toBe(
      'availability.since.private Sep 10, 2020 · Mixed anew',
    )
  })
})
