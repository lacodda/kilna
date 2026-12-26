import { describe, expect, it } from 'vitest'
import type { ProfileConfig, ProfileDifference } from '@/lib/api/types'
import { calledIn, fieldsOf, linesOf, placeOf } from '@/lib/profileDifference'

const one = (over: Partial<ProfileDifference>): ProfileDifference => ({
  id: 'prompts:check',
  collection: 'prompts',
  key: 'check',
  how: 'changed',
  was: null,
  now: null,
  after: null,
  ...over,
})

describe('the place of a difference', () => {
  const config = {
    work_kinds: [
      {
        key: 'song',
        label: { en: 'Song', ru: 'Песня' },
        release_kinds: [{ key: 'short', label: 'Short', fields: [] }],
      },
    ],
    vibe: { moods: [{ key: 'calm', label: 'Calm' }] },
  } as unknown as ProfileConfig

  it('is the list, and the entries it stands inside, by their names', () => {
    expect(placeOf('prompts', [config])).toEqual({ list: 'prompts', of: [] })
    expect(placeOf('work_kinds/song/axes', [config])).toEqual({ list: 'axes', of: ['Song'] })
    expect(placeOf('work_kinds/song/release_kinds/short/fields', [config])).toEqual({
      list: 'fields',
      of: ['Song', 'Short'],
    })
  })

  it('reads a list that stands in a part of the profile', () => {
    expect(placeOf('vibe/moods', [config])).toEqual({ list: 'moods', of: [] })
  })

  it('calls an entry nobody knows by its key', () => {
    expect(placeOf('work_kinds/demo/axes', [config])).toEqual({ list: 'axes', of: ['demo'] })
  })
})

describe('what a difference says', () => {
  it('names the thing by what it is called now, or was', () => {
    expect(calledIn(one({ was: { label: 'Old' }, now: { label: 'New' } }))).toBe('New')
    expect(calledIn(one({ how: 'removed', was: { label: 'Old' } }))).toBe('Old')
    expect(calledIn(one({ now: {} }))).toBe('check')
  })

  it('tells the fields of a changed thing, and none of an added one', () => {
    const changed = one({ was: { weight: 25, label: 'Hook' }, now: { weight: 30, label: 'Hook' } })
    expect(fieldsOf(changed)).toEqual([
      { field: 'weight', mine: '25', standard: '30', long: false },
    ])
    expect(fieldsOf(one({ how: 'added', now: { weight: 30 } }))).toEqual([])
  })

  it('counts a line rewritten once, and lines added as they come', () => {
    const lines = (mine: string, standard: string) =>
      linesOf({ field: 'method', mine, standard, long: true })
    expect(lines('a\nb\nc', 'a\nB\nc')).toBe(1)
    expect(lines('a\nb', 'a\nb\nc\nd')).toBe(2)
  })
})
