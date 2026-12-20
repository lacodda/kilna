// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from 'vitest'
import {
  loadColumnFilters,
  loadFilter,
  saveColumnFilters,
  saveFilter,
  type CatalogueFilter,
} from '@/lib/catalogue'
import { enterSpace, forgetSpace, keepInSpace } from '@/lib/spaceStore'

/*
 * What the catalogue was narrowed by is found again: on the way back from a
 * card, and after a restart (v0.245), in the space it was narrowed in.
 */

beforeEach(() => {
  localStorage.clear()
  forgetSpace()
})

describe('the remembered filter', () => {
  const kept = (value: unknown) => keepInSpace('catalogue.filter', value)

  it('starts showing everything', () => {
    expect(loadFilter()).toEqual({})
  })

  it('comes back as it was left', () => {
    const chosen: CatalogueFilter = { status: 'draft', gap: 'unscored', search: 'winter' }
    saveFilter(chosen)
    expect(loadFilter()).toEqual(chosen)
  })

  it("is the space's own (v0.245)", () => {
    enterSpace('first')
    saveFilter({ status: 'draft' })
    enterSpace('second')
    expect(loadFilter()).toEqual({})
    enterSpace('first')
    expect(loadFilter()).toEqual({ status: 'draft' })
  })

  it('refuses a gap this build cannot switch on', () => {
    // `hasGap` is exhaustive over the three; a fourth would fall through it.
    kept({ gap: 'unmastered' })
    expect(loadFilter()).toEqual({})
  })

  it('keeps a tag it was left holding', () => {
    kept({ tag: 'winter' })
    expect(loadFilter()).toEqual({ tag: 'winter' })
  })

  it.each([[{ status: 7 }], [{ tag: 7 }], [{ search: ['a'] }], [null], [[1, 2]], [42], ['hello']])(
    'refuses %j, which is not of its shape',
    (value) => {
      // An array is the one that gets through a plain `typeof` check: every
      // field of it reads as `undefined`, so it passes every test for a field
      // and comes back as a filter. It was doing exactly that.
      kept(value)
      expect(loadFilter()).toEqual({})
    },
  )

  it('keeps a status the profile no longer has', () => {
    // Unlike a gap, a status is the profile's own word: one that has been
    // renamed narrows to nothing, which the empty state already explains, and
    // dropping it silently would be the more confusing answer.
    kept({ status: 'retired' })
    expect(loadFilter()).toEqual({ status: 'retired' })
  })

  it('is remembered, but only as "on"', () => {
    saveFilter({ bookmarked: true })
    expect(loadFilter()).toEqual({ bookmarked: true })
    // A stored `false` is not a shape this build writes; it is read as no
    // filter rather than as a chip that is off.
    keepInSpace('catalogue.filter', { bookmarked: false })
    expect(loadFilter()).toEqual({})
  })
})

describe('the column filters, remembered beside it', () => {
  it('starts holding nothing', () => {
    expect(loadColumnFilters()).toEqual({})
  })

  it('comes back as it was left', () => {
    const held = { title: 'boat', statuses: ['draft'], stages: [20], marks: ['hook'] }
    saveColumnFilters(held)
    expect(loadColumnFilters()).toEqual(held)
  })

  it.each([
    [{ stages: ['polish'] }],
    [{ title: 3 }],
    [{ marks: 'hook' }],
    [{ statuses: [1] }],
    [[1]],
  ])('refuses %j, which is not of its shape', (value) => {
    keepInSpace('catalogue.columnFilters', value)
    expect(loadColumnFilters()).toEqual({})
  })
})
