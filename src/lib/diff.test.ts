import { describe, expect, it } from 'vitest'
import { changedLines, countChanges, differences, diffLines, diffWords } from '@/lib/diff'

/** `s:`/`a:`/`r:` prefixes, so a whole result reads on one line. */
const kinds = (before: string, after: string) =>
  diffLines(before, after).map((change) => `${change.kind[0]}:${change.text}`)

describe('diffLines', () => {
  it('reports no change when the text is the same', () => {
    expect(kinds('a\nb', 'a\nb')).toEqual(['s:a', 's:b'])
  })

  it('marks an inserted line and leaves its neighbours alone', () => {
    expect(kinds('a\nc', 'a\nb\nc')).toEqual(['s:a', 'a:b', 's:c'])
  })

  it('marks a deleted line', () => {
    expect(kinds('a\nb\nc', 'a\nc')).toEqual(['s:a', 'r:b', 's:c'])
  })

  it('reads a rewritten line as one line out and one line in', () => {
    expect(kinds('a\nold\nc', 'a\nnew\nc')).toEqual(['s:a', 'r:old', 'a:new', 's:c'])
  })

  it('puts the removal before the addition, so the old line reads first', () => {
    // Order is what a reader relies on: "this went, that came" rather than the
    // reverse. It falls out of the tie-break in the walk, which is easy to
    // flip by accident.
    expect(kinds('one', 'two')).toEqual(['r:one', 'a:two'])
  })

  it('counts both sides', () => {
    expect(countChanges(diffLines('a\nb\nc', 'a\nx\ny\nc'))).toEqual({ added: 2, removed: 1 })
  })

  // The property that matters more than any single case: the result has to
  // contain both texts. Keeping what stayed plus what went rebuilds the old
  // version; keeping what stayed plus what arrived rebuilds the new one. A diff
  // that loses a line anywhere breaks one of these.
  it.each([
    ['', 'a'],
    ['a', ''],
    ['a\nb\nc', 'a\nc'],
    ['a\nc', 'a\nb\nc'],
    [
      'The cranes go still.\nThe water keeps the noise.',
      'The cranes go still.\nThe harbour keeps it.\nAnd stops.',
    ],
    ['same\nsame\nsame', 'same\nsame\nsame'],
  ])('rebuilds both sides of %j → %j', (before, after) => {
    const changes = diffLines(before, after)
    expect(
      changes
        .filter((c) => c.kind !== 'added')
        .map((c) => c.text)
        .join('\n'),
    ).toBe(before)
    expect(
      changes
        .filter((c) => c.kind !== 'removed')
        .map((c) => c.text)
        .join('\n'),
    ).toBe(after)
  })

  it('refuses to compare two very long texts rather than freezing on them', () => {
    const huge = Array.from({ length: 2001 }, (_, n) => `line ${n}`).join('\n')
    const changes = diffLines(huge, `${huge}\nand one more`)
    // Whole-text removal and addition: honest, and instant.
    expect(changes.map((c) => c.kind)).toEqual(['removed', 'added'])
  })
})

describe('changedLines', () => {
  it('numbers the moved lines on each side', () => {
    const changes = diffLines('a\nb\nc', 'a\nx\nc\nd')
    const lines = changedLines(changes)
    expect([...lines.removed]).toEqual([1])
    expect([...lines.added]).toEqual([1, 3])
  })

  it('marks nothing when nothing moved', () => {
    const lines = changedLines(diffLines('a\nb', 'a\nb'))
    expect(lines.added.size).toBe(0)
    expect(lines.removed.size).toBe(0)
  })
})

describe('a diff by the word (v0.171)', () => {
  it('keeps what stands, and reads back each side exactly as written', () => {
    const before = 'the road as a witness\n\nand nothing more'
    const after = 'the road as a judge\n\nand nothing more'
    const changes = diffWords(before, after)
    expect(changes).toEqual([
      { kind: 'same', text: 'the road as a ' },
      { kind: 'removed', text: 'witness' },
      { kind: 'added', text: 'judge' },
      { kind: 'same', text: '\n\nand nothing more' },
    ])
    const side = (drop: 'added' | 'removed') =>
      changes
        .filter((change) => change.kind !== drop)
        .map((change) => change.text)
        .join('')
    expect(side('added')).toBe(before)
    expect(side('removed')).toBe(after)
  })

  it('says nothing changed of the same text, and everything of a new one', () => {
    expect(diffWords('one two', 'one two')).toEqual([{ kind: 'same', text: 'one two' }])
    expect(diffWords('', 'one two')).toEqual([{ kind: 'added', text: 'one two' }])
  })
})

describe('differences', () => {
  const places = (before: string, after: string) =>
    differences(diffLines(before, after)).map(({ before: gone, after: came }) => [
      [gone.from, gone.count],
      [came.from, came.count],
    ])

  it('takes lines next to each other for one place', () => {
    expect(places('a\nb\nc\nd', 'a\nB\nC\nd')).toEqual([
      [
        [1, 2],
        [1, 2],
      ],
    ])
  })

  it('says where each side is after lines came or went', () => {
    expect(places('a\ngone\nb\nc', 'a\nb\ncame\nc')).toEqual([
      [
        [1, 1],
        [1, 0],
      ],
      [
        [3, 0],
        [2, 1],
      ],
    ])
  })

  it('finds none in two texts that are the same', () => {
    expect(places('a\nb', 'a\nb')).toEqual([])
  })
})
