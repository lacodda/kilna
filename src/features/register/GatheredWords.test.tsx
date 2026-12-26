import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { GatheredWord, Gathering, NewTerm, ProfileConfig, TextCheck } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What the register gathered by itself (v1.38, ADR 0196): the words stand
 * apart from the terms until the person says what each is - a term, or not a
 * repeat - and are marked in a text meanwhile.
 */

const words = en.register.gathered

function gathered(word: string, extra: Partial<GatheredWord> = {}): GatheredWord {
  return { stem: word, word, works: 12, times: 9.2, fresh: false, ...extra }
}

let backend: Backend
let found: Gathering

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  found = {
    counted_at: NOW,
    works: 184,
    words: [
      gathered('wind', { works: 46 }),
      gathered('ferry', { works: 19, times: 60.4, fresh: true }),
      gathered('salt', { works: 18, times: null }),
    ],
    gone: ['compass'],
    dismissed: ['harbour'],
  }
  const without = (word: string) => {
    found = { ...found, words: found.words.filter((one) => one.word !== word) }
  }
  const place = studio()
  backend = mockBackend({
    ...answersFor(place),
    gathered_words: () => found,
    recount_gathered: () => found,
    gathered_card: ({ word }) => ({
      forms: [word as string, `${word as string}s`],
      uses: Array.from({ length: 10 }, (_, index) => ({
        work_id: `w-${String(index)}`,
        title: `Song ${String(index)}`,
        kind: 'song',
        found: 10 - index,
        named: false,
      })),
    }),
    create_term: ({ term }) => {
      const asked = term as NewTerm
      without(asked.word)
      return { id: 't-new', word: asked.word }
    },
    dismiss_gathered: ({ word }) => {
      without(word as string)
      return null
    },
    restore_gathered: () => null,
    // The space is read again after the write, and answers what was written:
    // the studio answers with its own profile, so it is the one written to.
    update_profile_config: ({ config }) => {
      place.profile = { ...place.profile, config: config as ProfileConfig }
      return place.profile
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
})

async function register(path = '/register') {
  const { client } = renderApp(path)
  await settled(client)
  const main = await screen.findByRole('main')
  return { client, main }
}

describe('the words the register gathered', () => {
  it('stand apart from the terms, with when they were counted and what is new', async () => {
    const { client, main } = await register()
    expect(within(main).queryByText('wind')).toBeNull()
    fireEvent.click(within(main).getByRole('button', { name: /^Gathered\s*3$/ }))
    await settled(client)

    expect(within(main).getByRole('button', { name: /wind/ })).toHaveTextContent(
      words.times_other.replace('{{count}}', '9'),
    )
    expect(within(main).getByRole('button', { name: /ferry/ })).toHaveTextContent(words.new)
    // A language with no list of ranks says no multiple.
    expect(within(main).getByRole('button', { name: /salt/ })).not.toHaveTextContent('times')
    const line = within(main).getByRole('status')
    expect(line).toHaveTextContent('184 texts')
    expect(line).toHaveTextContent('1 new word, 1 gone')
    expect(within(line).getByTitle('compass')).toBeInTheDocument()
  })

  it('become terms, and the next one opens in its place', async () => {
    const { client, main } = await register('/register?gathered=wind')
    expect(
      await within(main).findByText(/Said in 46 of 184 texts\..*Forms: wind, winds\./),
    ).toBeInTheDocument()
    expect(within(main).getByText('Song 7')).toBeInTheDocument()
    expect(within(main).queryByText('Song 8')).toBeNull()
    fireEvent.click(within(main).getByRole('button', { name: 'Show all 10' }))
    expect(within(main).getByText('Song 8')).toBeInTheDocument()

    const choices = within(main).getByRole('group', { name: words.what })
    fireEvent.click(within(choices).getByRole('button', { name: /^Limited/ }))
    await settled(client)

    expect(backend.argsOf('create_term')).toEqual([{ term: { word: 'wind', strictness: 'limit' } }])
    expect(await within(main).findByRole('heading', { name: 'ferry' })).toBeInTheDocument()
    expect(within(main).queryByRole('button', { name: /wind/ })).toBeNull()
  })

  it('are said not to be a repeat, and gathered again', async () => {
    const { client, main } = await register('/register?gathered=salt')
    const choices = await within(main).findByRole('group', { name: words.what })
    fireEvent.click(within(choices).getByRole('button', { name: new RegExp(words.notRepeat) }))
    await settled(client)
    expect(backend.argsOf('dismiss_gathered')).toEqual([{ word: 'salt' }])
    // The last of the list: the one before it is opened.
    expect(await within(main).findByRole('heading', { name: 'ferry' })).toBeInTheDocument()

    fireEvent.click(within(main).getByRole('button', { name: 'Not a repeat: 1' }))
    fireEvent.click(
      within(main).getByRole('button', { name: words.restore.replace('{{word}}', 'harbour') }),
    )
    await waitFor(() => expect(backend.argsOf('restore_gathered')).toEqual([{ word: 'harbour' }]))
  })

  it('are gathered no more when the space is told so, and counted at once when told again', async () => {
    const { client, main } = await register('/register?gathered=wind')
    const gathers = await within(main).findByRole('switch', { name: words.switch })
    expect(gathers).toHaveAttribute('aria-checked', 'true')
    fireEvent.click(gathers)
    await waitFor(() => expect(within(main).getByText(words.off)).toBeInTheDocument())
    // Not of the word that was open: nothing is gathered at all.
    found = { ...found, words: [] }
    await client.invalidateQueries()
    expect(await within(main).findByText(words.offTitle)).toBeInTheDocument()
    const sent = () =>
      backend
        .argsOf('update_profile_config')
        .map((args) => (args.config as ProfileConfig).gather_words)
    expect(sent()).toEqual([false])
    expect(backend.argsOf('recount_gathered')).toEqual([])

    await settled(client)
    fireEvent.click(gathers)
    await waitFor(() => expect(backend.argsOf('recount_gathered')).toHaveLength(1))
    expect(sent()).toEqual([false, undefined])
  })

  it('that has been spoken of says so instead of an empty card', async () => {
    const { main } = await register('/register?gathered=harbour')
    expect(
      await within(main).findByText(words.settled.replace('{{word}}', 'harbour')),
    ).toBeInTheDocument()
  })
})

describe('the register before the texts are counted', () => {
  it('says so, rather than that there is nothing to go through', async () => {
    found = { counted_at: null, works: 0, words: [], gone: [], dismissed: [] }
    const { client, main } = await register()
    fireEvent.click(within(main).getByRole('button', { name: /^Gathered/ }))
    await settled(client)
    expect(within(main).getByText(words.uncounted)).toBeInTheDocument()
    expect(within(main).queryByText(words.nothing)).toBeNull()
  })
})

describe('a gathered word in a text', () => {
  it('is dotted under, counted by the check, and one press from saying what it is', async () => {
    const lyric = '[Verse]\nThe wind on the water'
    const place = studio()
    place.versions.find((version) => version.id === IDS.lyrics)!.body = lyric
    const at = lyric.indexOf('wind')
    backend = mockBackend({
      ...answersFor(place),
      gathered_words: () => found,
      gathered_card: () => ({ forms: ['wind'], uses: [] }),
      check_text: (): TextCheck => ({
        repeats: [],
        terms: [],
        gathered: [
          { word: 'wind', count: 1, works: 46 },
          ...Array.from({ length: 7 }, (_, index) => ({
            word: `word-${String(index)}`,
            count: 1,
            works: 20,
          })),
        ],
        marks: [{ start: at, end: at + 4, gathered: 0 }],
        stress: [],
        accents: [],
        syllables: [],
        phrases: [],
        unknown: [],
      }),
    })
    const { client, main } = await register(`/works/${IDS.song}/versions?version=${IDS.lyrics}`)
    await waitFor(() => {
      expect(within(main).getByText('wind').closest('mark')).toHaveClass('term-gathered')
    })
    fireEvent.click(
      within(main).getByRole('button', { name: new RegExp(`^${en.register.inText}`) }),
    )
    // The first few, and the rest when asked for.
    expect(await within(main).findByTitle(/word-4:/)).toBeInTheDocument()
    expect(within(main).queryByTitle(/word-5:/)).toBeNull()
    fireEvent.click(within(main).getByRole('button', { name: '2 more' }))
    expect(within(main).getByTitle(/word-6:/)).toBeInTheDocument()
    fireEvent.click(within(main).getByTitle(/wind: ×1 here, in 46 works/))
    await settled(client)
    const card = await screen.findByRole('heading', { name: 'wind' })
    expect(card).toBeInTheDocument()
  })
})
