import { describe, expect, it } from 'vitest'
import { assembled, mergeRows, type MergeRow, type Side } from '@/lib/merge'

const differing = (rows: MergeRow[]) =>
  rows.flatMap((row, index) =>
    row.kind === 'differ' ? [{ index, run: row.run, a: row.a, b: row.b }] : [],
  )

const all = (rows: MergeRow[], side: Side) =>
  new Map(differing(rows).map(({ index }) => [index, side] as const))

describe('mergeRows', () => {
  it('sets a rewritten line beside what it was', () => {
    const rows = mergeRows('a\nthe lamp is low\nc', 'a\nthe lamp is out\nc')
    expect(differing(rows)).toEqual([
      { index: 1, run: 0, a: ['the lamp is low'], b: ['the lamp is out'] },
    ])
  })

  it('finds the line a line was made from when one was added above it', () => {
    const rows = mergeRows(
      'the lamp is low\nthe tide is out',
      'nobody rows home\nthe lamp is out\nthe tide is in',
    )
    expect(differing(rows).map(({ a, b }) => [a[0], b[0]])).toEqual([
      [undefined, 'nobody rows home'],
      ['the lamp is low', 'the lamp is out'],
      ['the tide is out', 'the tide is in'],
    ])
  })

  it('does not set the name of a part beside a line of it', () => {
    const rows = mergeRows('x\nburn on\ny', 'x\n[Bridge]\ny')
    expect(differing(rows)).toHaveLength(2)
  })

  it('offers no choice about a blank line', () => {
    const rows = mergeRows('a\n\nz', 'a\n\nnew one\nnew two\n\nz')
    expect(differing(rows).map(({ b }) => b)).toEqual([['new one'], ['new two', '']])
  })

  it('counts the runs, so a whole one is taken at once', () => {
    const rows = mergeRows('1\nk\n2\n3', 'one\nk\ntwo\nthree')
    expect(differing(rows).map(({ run }) => run)).toEqual([0, 1, 1])
  })
})

describe('assembled', () => {
  // Whatever the pairing, taking one side everywhere is that version: no line
  // is lost and none is made up.
  it.each([
    ['a\nb\nc', 'a\nx\ny\nc'],
    ['', 'one\ntwo'],
    ['one\n\n\ntwo\n', '\n\none\ntwo\nthree\n\n'],
    ['[Verse]\nl1\n\n[Chorus]\nc1\nc2', '[Verse 1]\nl1\nl2\n\n[Bridge]\nb\n\n[Chorus]\nc2\nc1\n'],
    ['same', 'same'],
    ['  \nx', 'y\n \n\n'],
  ])('is either version when one side is taken everywhere', (a, b) => {
    const rows = mergeRows(a, b)
    expect(assembled(rows, new Map())).toBe(a)
    expect(assembled(rows, all(rows, 'a'))).toBe(a)
    expect(assembled(rows, all(rows, 'b'))).toBe(b)
  })

  it('takes one line from there and keeps the rest', () => {
    const rows = mergeRows('a1\nk\nb1', 'a2\nk\nb2')
    expect(assembled(rows, new Map([[2, 'b']]))).toBe('a1\nk\nb2')
  })

  it('keeps both, with the blank line after the two', () => {
    const rows = mergeRows('old\n\nk', 'new\nk')
    expect(assembled(rows, all(rows, 'both'))).toBe('old\nnew\n\nk')
  })
})
