import { describe, expect, it } from 'vitest'
import { FIELDS, formatQuery, parseQuery, type Vocabulary } from './searchQuery'
import type { CatalogueFilter } from '@/lib/catalogue'
import en from '@/i18n/locales/en.json'
import ru from '@/i18n/locales/ru.json'

const vocabulary: Vocabulary = {
  statuses: [
    { key: 'draft', label: 'Draft' },
    { key: 'ready', label: 'Ready' },
  ],
  kinds: [{ key: 'song', label: 'Song' }],
  stages: [
    { key: 'idea', label: 'idea / untouched', percent: 0 },
    { key: 'almost', label: 'almost ready / polishing', percent: 75 },
    { key: 'final', label: 'Mixed and mastered', percent: 100 },
  ],
  tiers: [
    { key: 'clip', label: 'Clip' },
    { key: 'pic', label: 'Picture' },
  ],
  collections: [
    { key: 'col-deep', label: 'Deep time' },
    { key: 'col-winter', label: 'Winter' },
  ],
  moods: [
    { key: 'dark', label: 'Dark' },
    { key: 'warm', label: 'Bright' },
  ],
  characters: [{ key: 'edgy', label: 'Raw' }],
  complexities: [{ key: 'complex', label: 'Complex' }],
}

describe('parseQuery', () => {
  it('reads a bare line as text and nothing else', () => {
    const parsed = parseQuery('harbour lights', vocabulary)

    expect(parsed.text).toBe('harbour lights')
    expect(parsed.filter).toEqual({})
    expect(parsed.unknown).toEqual([])
  })

  it('reads operators and free text from one line', () => {
    const parsed = parseQuery('winter tier:clip status:draft', vocabulary)

    expect(parsed.filter).toEqual({ tier: 'clip', status: 'draft' })
    expect(parsed.text).toBe('winter')
  })

  it('keeps a quoted phrase whole', () => {
    const parsed = parseQuery('"paper boats" tier:clip', vocabulary)

    expect(parsed.text).toBe('paper boats')
    expect(parsed.filter.tier).toBe('clip')
  })

  it('accepts the label a person can see, not only the key', () => {
    // The screen says "Picture"; the key is `pic`. Typing what is on screen is
    // not a mistake.
    expect(parseQuery('tier:Picture', vocabulary).filter.tier).toBe('pic')
    expect(parseQuery('status:READY', vocabulary).filter.status).toBe('ready')
  })

  it('takes a tag as written, since tags have no fixed list', () => {
    expect(parseQuery('tag:зима', vocabulary).filter.tag).toBe('зима')
  })

  it('resolves a value regardless of case, in Russian too', () => {
    const russian: Vocabulary = {
      statuses: [{ key: 'draft', label: 'Черновик' }],
      kinds: [],
      tiers: [],
      stages: [],
      collections: [],
    }
    expect(parseQuery('status:ЧЕРНОВИК', russian).filter.status).toBe('draft')
  })

  it('reads a collection by the name a person sees, and holds its id', () => {
    expect(parseQuery('collection:"deep time"', vocabulary).filter.collection).toBe('col-deep')
    expect(parseQuery('collection:col-winter', vocabulary).filter.collection).toBe('col-winter')
    const missing = parseQuery('collection:Summer', vocabulary)
    expect(missing.filter.collection).toBeUndefined()
    expect(missing.unknown).toEqual([{ field: 'collection', value: 'Summer' }])
  })

  it('reads what a work feels like by a key or a word of each line', () => {
    const parsed = parseQuery('mood:bright character:edgy complexity:COMPLEX tide', vocabulary)
    expect(parsed.filter).toEqual({ mood: 'warm', character: 'edgy', complexity: 'complex' })
    expect(parsed.text).toBe('tide')
    // Written back by key, and read back the same.
    const line = formatQuery(parsed.filter)
    expect(line).toBe('mood:warm character:edgy complexity:complex')
    expect(parseQuery(line, vocabulary).filter).toEqual(parsed.filter)
    // A word the profile does not have is said, not guessed.
    expect(parseQuery('mood:sunny', vocabulary).unknown).toEqual([
      { field: 'mood', value: 'sunny' },
    ])
  })

  it('reads a stage by its key, its words or its number', () => {
    for (const line of [
      'stage:almost',
      'stage:ALMOST',
      'stage:polishing',
      'stage:75',
      // A number of the scale before v0.119 lands on its stop.
      'stage:83',
    ]) {
      expect(parseQuery(line, vocabulary).filter.stage, line).toBe(75)
    }
    // The whole label, which has a space in it, is written in quotes like any
    // other value - and the line's own words find a stop the profile renamed,
    // in either language.
    for (const line of ['stage:final', 'stage:финал', 'stage:100']) {
      expect(parseQuery(line, vocabulary).filter.stage, line).toBe(100)
    }
    expect(parseQuery('stage:идея', vocabulary).filter.stage).toBe(0)
  })

  // The number is what is stored and what `formatQuery` writes, so a line
  // written on one machine has to parse on another whose profile calls the
  // same stop something else.
  it('writes a stage back as its number, and reads it back', () => {
    const line = formatQuery({ stage: 75 })
    expect(line).toBe('stage:75')
    expect(parseQuery(line, vocabulary).filter.stage).toBe(75)
  })

  it('reports a stage the profile does not have rather than filtering on it', () => {
    const parsed = parseQuery('stage:demo', vocabulary)
    expect(parsed.filter.stage).toBeUndefined()
    expect(parsed.unknown).toEqual([{ field: 'stage', value: 'demo' }])
  })

  // A stage of zero is a judgement — "this is a bare idea" — and `0` is falsy
  // in a language where that matters. A filter that quietly dropped it would
  // make the first stop the only one that cannot be searched for.
  it('keeps a stage of zero', () => {
    expect(parseQuery('stage:idea', vocabulary).filter.stage).toBe(0)
    expect(formatQuery({ stage: 0 })).toBe('stage:0')
  })

  // The reason unknown fields are not an error: a title can contain a colon,
  // and refusing it would make the box worse than the plain one it replaced.
  it('leaves a colon it does not recognise inside the text', () => {
    const parsed = parseQuery('Ratio: a love song', vocabulary)

    expect(parsed.text).toBe('Ratio: a love song')
    expect(parsed.filter).toEqual({})
  })

  it('reports a value this profile does not have instead of silently dropping it', () => {
    const parsed = parseQuery('tier:gold', vocabulary)

    expect(parsed.filter.tier).toBeUndefined()
    expect(parsed.unknown).toEqual([{ field: 'tier', value: 'gold' }])
    // Not swept into the text either — that would search titles for "tier:gold".
    expect(parsed.text).toBe('')
  })

  it('ignores a field being typed, before its value exists', () => {
    const parsed = parseQuery('tier:', vocabulary)

    expect(parsed.filter).toEqual({})
    expect(parsed.unknown).toEqual([])
  })

  it('keeps the last of a repeated field', () => {
    expect(parseQuery('tier:clip tier:pic', vocabulary).filter.tier).toBe('pic')
  })

  it('ignores the case of the field name', () => {
    expect(parseQuery('TIER:clip', vocabulary).filter.tier).toBe('clip')
  })

  it('holds a value with a space in it when quoted', () => {
    const spaced: Vocabulary = { ...vocabulary, tiers: [{ key: 'b', label: 'B side' }] }
    expect(parseQuery('tier:"B side"', spaced).filter.tier).toBe('b')
  })

  it('is empty for an empty line', () => {
    const parsed = parseQuery('   ', vocabulary)

    expect(parsed.text).toBe('')
    expect(parsed.filter).toEqual({})
  })
})

// The box's tooltip is the only place its fields are listed. It named four
// while the box read five - `stage:` arrived without it - and `collection:`
// would have been the sixth it kept quiet about.
describe('the hint over the box', () => {
  it.each([
    ['en', en.catalogue.queryHint],
    ['ru', ru.catalogue.queryHint],
  ])('names every field the box reads, in %s', (_, hint) => {
    for (const field of FIELDS) expect(hint, field).toContain(`${field}:`)
  })
})

describe('formatQuery', () => {
  it('writes a filter back as a line the parser reads the same way', () => {
    const filter: CatalogueFilter = {
      status: 'draft',
      tier: 'clip',
      tag: 'winter',
      search: 'harbour',
    }

    const line = formatQuery(filter)
    const parsed = parseQuery(line, vocabulary)

    expect(parsed.filter.status).toBe('draft')
    expect(parsed.filter.tier).toBe('clip')
    expect(parsed.filter.tag).toBe('winter')
    expect(parsed.text).toBe('harbour')
  })

  it('quotes a value that would otherwise come back as two terms', () => {
    const line = formatQuery({ tag: 'late winter' })

    expect(line).toBe('tag:"late winter"')
    expect(parseQuery(line, vocabulary).filter.tag).toBe('late winter')
  })

  it('quotes free text with a space in it', () => {
    const line = formatQuery({ search: 'paper boats' })

    expect(parseQuery(line, vocabulary).text).toBe('paper boats')
  })

  it('is empty when nothing narrows', () => {
    expect(formatQuery({})).toBe('')
  })

  // The gap chips are not part of the line: they have their own row of
  // controls, and writing them into the box would give two ways to unset one
  // thing that disagree.
  it('leaves the gap out of the line', () => {
    expect(formatQuery({ gap: 'unscored' })).toBe('')
  })

  it('writes a collection by its name, and reads the name back to the same one', () => {
    const line = formatQuery({ collection: 'col-deep' }, vocabulary)
    expect(line).toBe('collection:"Deep time"')
    expect(parseQuery(line, vocabulary).filter.collection).toBe('col-deep')
  })

  // A name that would not come back to the same collection is no name to
  // write: the line must parse to the filter it was written from.
  it('writes the id when the name would find another collection or none', () => {
    expect(formatQuery({ collection: 'col-deep' })).toBe('collection:col-deep')
    const twins: Vocabulary = {
      ...vocabulary,
      collections: [
        { key: 'col-a', label: 'Untitled' },
        { key: 'col-b', label: 'Untitled' },
      ],
    }
    const line = formatQuery({ collection: 'col-b' }, twins)
    expect(line).toBe('collection:col-b')
    expect(parseQuery(line, twins).filter.collection).toBe('col-b')
    const quoted: Vocabulary = {
      ...vocabulary,
      collections: [{ key: 'col-q', label: 'The "B" side' }],
    }
    expect(formatQuery({ collection: 'col-q' }, quoted)).toBe('collection:col-q')
  })
})

describe('when a work went out, and when its cover changed (v0.235)', () => {
  it('reads a year, a month or a day, and writes it back', () => {
    for (const [line, filter] of [
      ['released:2024', { released: '2024' }],
      ['released:03.2024', { released: '2024-03' }],
      ['cover:2026-12-19', { cover: '2026-12-19' }],
    ] as const) {
      const parsed = parseQuery(line, vocabulary)
      expect(parsed.filter).toEqual(filter)
      expect(parsed.unknown).toEqual([])
      expect(parseQuery(formatQuery(parsed.filter), vocabulary).filter).toEqual(filter)
    }
  })

  it('says what is not a date rather than narrowing to nothing', () => {
    const parsed = parseQuery('released:march', vocabulary)
    expect(parsed.filter).toEqual({})
    expect(parsed.unknown).toEqual([{ field: 'released', value: 'march' }])
  })
})
