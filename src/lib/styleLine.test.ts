import { describe, expect, it } from 'vitest'
import type { ChannelDna, Composition, DnaPhrase, LinePick, StyleBrick } from '@/lib/api/types'
import {
  against,
  filedBlocks,
  moved,
  offersOf,
  phraseKey,
  rolled,
  sameLine,
  shelved,
  toggled,
} from '@/lib/styleLine'

const line: LinePick[] = [
  { text: 'dream pop', type_key: 'genre' },
  { text: 'soft-spoken voice', type_key: 'voice' },
  { text: 'tape hiss' },
]
const words = (of: readonly LinePick[]) => of.map((pick) => pick.text)

const own = (phrase: string, type_key: string | undefined, works: number, brick_id?: string) =>
  ({
    phrase,
    key: phraseKey(phrase),
    works,
    ...(type_key === undefined ? {} : { type_key }),
    ...(brick_id === undefined ? {} : { brick_id }),
  }) as DnaPhrase

const brick = (id: string, phrase: string) =>
  ({ id, type_key: 'genre', name: phrase, description: phrase }) as StyleBrick

describe('a line of phrases', () => {
  it('takes a phrase once, however it is spelled', () => {
    expect(words(toggled(line, { text: 'warm pads' }))).toEqual([...words(line), 'warm pads'])
    expect(words(toggled(line, { text: 'Soft spoken Voice' }))).toEqual(['dream pop', 'tape hiss'])
    expect(toggled(line, { text: '  ' })).toEqual(line)
  })

  it('moves a phrase as far as there is a place', () => {
    expect(words(moved(line, 'tape hiss', -1))).toEqual([
      'dream pop',
      'tape hiss',
      'soft-spoken voice',
    ])
    expect(moved(line, 'dream pop', -1)).toEqual(line)
    expect(moved(line, 'tape hiss', 1)).toEqual(line)
  })

  it('is another line in another order, and says what came and went', () => {
    expect(sameLine(line, moved(line, 'tape hiss', -1))).toBe(false)
    expect(sameLine(line, [...line])).toBe(true)
    const next = toggled(toggled(line, { text: 'dream pop' }), { text: 'warm pads' })
    expect(words(against(next, line).added)).toEqual(['warm pads'])
    expect(words(against(next, line).removed)).toEqual(['dream pop'])
  })

  it('files the blocks of the phrases the dictionary cannot tell', () => {
    expect(
      filedBlocks([
        { text: 'Tape-Hiss', key: 'tape hiss', type_key: 'effects' },
        { text: 'dream pop', key: 'dream pop', type_key: 'genre', brick_id: 'b' },
        { text: 'odd', key: 'odd' },
      ]),
    ).toEqual({ 'tape hiss': 'effects' })
  })
})

describe('the dice', () => {
  const composition = {
    key: 'sound',
    parts: [
      { type: 'genre', min: 1, max: 1 },
      { type: 'voice', min: 1, max: 2 },
      { type: 'mix', min: 1 },
    ],
  } as unknown as Composition
  const dna: ChannelDna = {
    works: 3,
    out: [own('trance', 'genre', 2)],
    phrases: [
      own('dream pop', 'genre', 2, 'b-dream'),
      own('gone genre', 'genre', 5, 'b-gone'),
      own('soft voice', 'voice', 1),
      own('low voice', 'voice', 1),
      own('nowhere', undefined, 9),
    ],
  }

  it('take the channel’s phrases only, each block within its bounds, in its order', () => {
    for (const chance of [0, 0.4, 0.99]) {
      const got = rolled(dna, composition, new Set(['b-dream']), () => chance)
      expect(got[0]).toEqual({ text: 'dream pop', type_key: 'genre' })
      const voices = got.slice(1)
      expect(voices.length).toBeGreaterThanOrEqual(1)
      expect(voices.length).toBeLessThanOrEqual(2)
      expect(new Set(words(voices)).size).toBe(voices.length)
      expect(voices.every((one) => one.type_key === 'voice')).toBe(true)
    }
  })
})

describe('what a block offers', () => {
  it('is the channel’s own first, then the dictionary, and nothing it let go', () => {
    const offers = offersOf(
      [brick('a', 'hard techno'), brick('b', 'dream pop')],
      [
        own('dream pop', 'genre', 2, 'b'),
        own('basement folk', 'genre', 3),
        own('switched off', 'genre', 7, 'c'),
        own('soft voice', 'voice', 9),
      ],
      'genre',
    )
    expect(offers.map(({ text, works }) => [text, works])).toEqual([
      ['basement folk', 3],
      ['dream pop', 2],
      ['hard techno', 0],
    ])
  })
  it('puts the offers on shelves: the channel’s own, the families, the rest', () => {
    const filed = (id: string, phrase: string, family: string | null) => ({
      ...brick(id, phrase),
      family,
    })
    const offers = offersOf(
      [
        filed('a', 'hard techno', 'electronic'),
        filed('b', 'dream pop', 'dream'),
        filed('c', 'shoegaze', 'dream'),
        filed('d', 'harbour song', null),
        filed('e', 'lost one', 'gone'),
      ],
      [own('dream pop', 'genre', 2, 'b')],
      'genre',
    )
    const shelves = shelved(offers, [{ key: 'rock' }, { key: 'dream' }, { key: 'electronic' }])
    expect(shelves.map((one) => [one.key, one.offers.map(({ text }) => text)])).toEqual([
      ['dna', ['dream pop']],
      ['family:dream', ['shoegaze']],
      ['family:electronic', ['hard techno']],
      ['unfiled', ['harbour song', 'lost one']],
    ])
  })
})
