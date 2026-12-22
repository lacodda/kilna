import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { AXES, FACETS, answersFacets, facetKey, orderedFacets } from './facets'
import en from '@/i18n/locales/en.json'

describe('the vocabulary of facets', () => {
  it('is the one the backend holds a style to', () => {
    const rust = readFileSync(
      new URL('../../src-tauri/src/style_facet.rs', import.meta.url),
      'utf8',
    )
    const table = /pub const AXES[^=]*= \[([\s\S]*?)\n\];/.exec(rust)?.[1] ?? ''
    const words = [...table.matchAll(/"([^"]+)"/g)].map((match) => match[1])
    expect(words).toEqual(AXES.flatMap(({ axis, values }) => [axis, ...values]))
  })

  it('has words for every facet and no words for one there is not', () => {
    expect(Object.keys(en.styles.facets.values)).toEqual(FACETS.map(facetKey))
    expect(Object.keys(en.styles.facets.axis)).toEqual(AXES.map(({ axis }) => axis))
  })
})

describe('narrowing by facets', () => {
  const neon = {
    facets: ['era:1980s', 'genre:club', 'technique:light'],
    source: 'pack:night-city',
  }

  it('takes any value of an axis and every axis asked', () => {
    expect(answersFacets(neon, [])).toBe(true)
    expect(answersFacets(neon, ['era:1970s', 'era:1980s'])).toBe(true)
    expect(answersFacets(neon, ['era:1980s', 'genre:noir'])).toBe(false)
  })

  it('takes the pack as an axis of its own', () => {
    expect(answersFacets(neon, ['pack:night-city', 'genre:club'])).toBe(true)
    expect(answersFacets(neon, ['pack:film-photo'])).toBe(false)
    expect(answersFacets({ facets: [], source: null }, ['pack:film-photo'])).toBe(false)
  })

  it('keeps the vocabulary order, whatever order they were picked in', () => {
    expect(orderedFacets(['script:latin', 'era:1980s', 'era:1980s'])).toEqual([
      'era:1980s',
      'script:latin',
    ])
  })
})
