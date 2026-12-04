import { describe, expect, it } from 'vitest'
import type { PackBrick, StyleBrick } from '@/lib/api/types'
import { differing, wordsOfBrick, wordsOfPackBrick } from './brickWords'

const say = (label: unknown) =>
  label === null || label === undefined
    ? ''
    : typeof label === 'string'
      ? label
      : ((label as Record<string, string>).en ?? '')

const mine = {
  name: 'Hard grain',
  label: { en: 'Hard grain', ru: 'Зерно' },
  description: 'hard grain, my own way',
  when_to_use: 'night shots',
  explanation: null,
  colours: [],
  contract: { needs: ['subject:person'] },
} as unknown as StyleBrick

const packs: PackBrick = {
  key: 'grain',
  type: 'image-style',
  label: { en: 'Hard grain', ru: 'Зерно' },
  family: 'film-photo',
  description: 'hard grain',
  when: 'night shots',
  needs: ['subject:person'],
  conflicts: ['color:mono'],
}

describe('a style read beside what ships for it', () => {
  it('names only the fields the two say differently, in reading order', () => {
    expect(differing(wordsOfBrick(mine, say), wordsOfPackBrick(packs, say))).toEqual([
      'description',
      'conflicts',
    ])
  })

  it('finds nothing between a style and its own words', () => {
    const words = wordsOfBrick(mine, say)
    expect(differing(words, { ...words, description: ' hard grain, my own way ' })).toEqual([])
  })
})
