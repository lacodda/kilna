import { describe, expect, it } from 'vitest'
import type { StyleBrick, StyleType } from '@/lib/api/types'
import {
  answersSearch,
  facetCounts,
  keepRecent,
  onShelf,
  ranked,
  recentStyles,
  shelvesOf,
} from '@/lib/styleChoice'

const types = [
  {
    key: 'letters',
    label: 'Letters',
    families: [
      { key: 'brush', label: 'Brush and pen' },
      { key: 'neon', label: 'Neon signs' },
    ],
  },
] as unknown as StyleType[]

const brick = (id: string, more: Partial<StyleBrick> = {}): StyleBrick =>
  ({
    id,
    name: id,
    label: null,
    type_key: 'letters',
    family: null,
    description: null,
    when_to_use: null,
    set_key: null,
    source: null,
    facets: [],
    ...more,
  }) as unknown as StyleBrick

const none = () => []

describe('the search among styles', () => {
  it('puts a name over what a style is filed under, and that over its text', () => {
    const rows = [
      brick('Plain capitals', { description: 'Never a brush, never a drip.' }),
      brick('Wet ink', { family: 'brush' }),
      brick('Dry brush'),
      brick('Brushed steel'),
    ]
    const filed = (one: StyleBrick) => (one.family === 'brush' ? ['Brush and pen'] : [])
    expect(ranked(rows, 'brush', filed).map((one) => one.id)).toEqual([
      'Brushed steel',
      'Dry brush',
      'Wet ink',
      'Plain capitals',
    ])
  })

  it('asks every word, and keeps the order of what answers as well', () => {
    const rows = [brick('Red stencil'), brick('Red brush'), brick('Blue brush')]
    expect(ranked(rows, 'brush red', none).map((one) => one.id)).toEqual(['Red brush'])
    expect(ranked(rows, 'brush', none).map((one) => one.id)).toEqual(['Red brush', 'Blue brush'])
    expect(ranked(rows, '  ', none)).toHaveLength(3)
  })

  it('finds a shipped name in every language, whatever the case', () => {
    const one = brick('x', { label: { en: 'Fir tree', ru: 'Ёлка' } })
    expect(answersSearch(one, 'елка', none)).toBeGreaterThan(0)
    expect(answersSearch(one, 'FIR', none)).toBeGreaterThan(0)
    expect(answersSearch(one, 'oak', none)).toBe(0)
  })

  it('counts the opening of a later word as an opening', () => {
    expect(answersSearch(brick('unarm arm'), 'arm', none)).toBeGreaterThan(
      answersSearch(brick('unarm'), 'arm', none),
    )
  })
})

describe('where a style is looked for', () => {
  const rows = [
    brick('a', { set_key: 'a', family: 'brush', favorite: true }),
    brick('b', { source: 'pack:neon', family: 'neon' }),
    brick('c', { source: 'pack:neon', family: 'neon' }),
    brick('d', { family: 'brush' }),
  ]
  const words = { starter: 'Starter set', mine: 'Your own' }

  it('names the packs between the starter set and the own', () => {
    const { packs } = shelvesOf(rows, types, words)
    expect(packs.map((one) => [one.label, one.count])).toEqual([
      ['Starter set', 1],
      ['Neon signs', 2],
      ['Your own', 1],
    ])
  })

  it('leaves out a family that is a pack under the same name', () => {
    expect(shelvesOf(rows, types, words).families.map((one) => one.label)).toEqual([
      'Brush and pen',
    ])
    // One of the person's own filed there makes it more than the pack.
    const mixed = [...rows, brick('e', { family: 'neon' })]
    expect(shelvesOf(mixed, types, words).families).toHaveLength(2)
  })

  it('holds on every shelf what its row counts', () => {
    const { packs, families } = shelvesOf(rows, types, words)
    const needs = { types, house: new Set(['b']), recent: ['d'] }
    for (const { shelf, count } of [...packs, ...families]) {
      expect(rows.filter((one) => onShelf(one, shelf, needs))).toHaveLength(count)
    }
    const on = (shelf: Parameters<typeof onShelf>[1]) =>
      rows.filter((one) => onShelf(one, shelf, needs)).map((one) => one.id)
    expect(on('favorite')).toEqual(['a'])
    expect(on('house')).toEqual(['b'])
    expect(on('recent')).toEqual(['d'])
    expect(on('all')).toHaveLength(4)
  })
})

describe('the rest a chooser reads', () => {
  it('counts the facets some styles hold', () => {
    const counts = facetCounts([
      brick('a', { facets: ['era:1980s'] }),
      brick('b', { facets: ['era:1980s', 'genre:club'] }),
      brick('c', { facets: undefined }),
    ])
    expect([...counts]).toEqual([
      ['era:1980s', 2],
      ['genre:club', 1],
    ])
  })

  it('remembers what was taken last, once each and the latest first', () => {
    let kept: string | null = null
    const store = {
      getItem: () => kept,
      setItem: (_: string, value: string) => {
        kept = value
      },
    }
    for (const id of ['a', 'b', 'a']) keepRecent(id, store)
    expect(recentStyles(store)).toEqual(['a', 'b'])
    for (let n = 0; n < 80; n += 1) keepRecent(`s${String(n)}`, store)
    expect(recentStyles(store)).toHaveLength(60)
    kept = '{broken'
    expect(recentStyles(store)).toEqual([])
  })
})
