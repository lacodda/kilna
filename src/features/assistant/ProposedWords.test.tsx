import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Message, WordsPackage } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Words proposed in a chat (v0.90, ADR 0052) - by an agent's `propose_words`
 * or the Meanings action: the card reads each word with what keeping it would
 * write, a box beside each, and passes only the ticked ones to the one apply
 * every proposal goes through. Once kept, the mark says how many words the
 * record took.
 */

const CHAT = 'chat-lanterns'
const MESSAGE = 'm-words'

const PACKAGE: WordsPackage = {
  words: [
    {
      word: 'пульсар',
      phrase: true,
      shelf: 'space',
      sung: [{ written: 'пульсар', sung: 'пульсАр' }],
    },
    {
      word: 'a lighthouse nobody keeps',
      kind: 'image',
      strictness: 'limit',
      works: [{ id: IDS.song, title: 'Paper Lanterns' }],
      note: 'the lamp unlit / the keeper gone',
    },
    { word: 'маяк', phrase: true },
  ],
  dropped: [{ key: 'refusal.words.noLetters', params: { word: '—' } }],
}

/** Links and nothing else: an image the register has, in two songs, and a new one. */
const LINKS: WordsPackage = {
  words: [
    {
      word: 'gone for good',
      known: true,
      works: [
        { id: IDS.song, title: 'Paper Lanterns', line: 'he had let go already' },
        { id: 'w-ice', title: 'Ice drift' },
      ],
      changes: [{ field: 'works', was: '', becomes: 'Paper Lanterns, Ice drift' }],
    },
    {
      word: 'a letter unanswered',
      kind: 'image',
      strictness: 'limit',
      works: [{ id: 'w-salt', title: 'Salt' }],
    },
  ],
}

let backend: Backend
let pack: WordsPackage

function answer(meta: Record<string, unknown>): Message {
  return {
    id: MESSAGE,
    chat_id: CHAT,
    role: 'assistant',
    body: 'Three words for the record.',
    meta: { proposal: { kind: 'words', package: pack }, ...meta },
    created_at: NOW,
  }
}

function serve(meta: Record<string, unknown> = {}) {
  backend = mockBackend({
    ...answersFor(studio()),
    get_transcript: () => ({
      chat: {
        id: CHAT,
        profile_id: IDS.profile,
        work_id: IDS.song,
        title: 'Tighten the chorus',
        session_id: null,
        created_at: NOW,
        updated_at: NOW,
      },
      messages: [
        {
          id: 'm-ask',
          chat_id: CHAT,
          role: 'user',
          body: 'Tighten the chorus',
          meta: {},
          created_at: NOW,
        },
        answer(meta),
      ],
    }),
    apply_proposal: ({ messageId }) =>
      ({ message_id: messageId as string, at: NOW, terms: ['t-1', 't-2'] }) as Applied,
    answer_link: () => undefined,
  })
}

beforeEach(() => {
  pack = PACKAGE
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('words proposed in a chat', () => {
  it('reads each word with what keeping it writes, and keeps only the ticked ones', async () => {
    serve()
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    const take = await screen.findByRole('button', { name: en.words.keepAll })
    await settled(client)
    const card = take.closest('section')!
    expect(within(card).getByText(en.assistant.proposedWords)).toBeInTheDocument()
    // The shelf named is not there yet: keeping it makes one.
    expect(within(card).getByText(/a new shelf “space”/)).toBeInTheDocument()
    expect(within(card).getByText('пульсАр')).toBeInTheDocument()
    expect(
      within(card).getByText('to the register: Limited · works: “Paper Lanterns”'),
    ).toBeInTheDocument()
    // What could not be read is said, not dropped.
    expect(within(card).getByText('“—” has no letters.')).toBeInTheDocument()

    fireEvent.click(within(card).getByRole('checkbox', { name: 'Keep “пульсар”' }))
    await act(async () => fireEvent.click(within(card).getByRole('button', { name: 'Keep 2' })))
    await settled(client)

    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: MESSAGE, overrides: { items: ['word:1', 'word:2'] } },
    ])
    expect(backend.unanswered).toEqual([])
  })

  it('applies the whole package when every box is ticked', async () => {
    serve()
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    await act(async () =>
      fireEvent.click(await screen.findByRole('button', { name: en.words.keepAll })),
    )
    await settled(client)

    expect(backend.argsOf('apply_proposal')).toEqual([{ messageId: MESSAGE, overrides: null }])
  })

  it('says how many words the record took once kept', async () => {
    serve({ applied: { message_id: MESSAGE, at: NOW, terms: ['t-1', 't-2'] } })
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    expect(await screen.findByText('2 words kept.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.words.openPhrases })).toBeInTheDocument()
    expect(screen.queryByRole('checkbox')).toBeNull()
  })
})

describe('links proposed in a chat', () => {
  beforeEach(() => {
    pack = LINKS
  })

  it('answers one link at a press, and leaves the others waiting', async () => {
    serve()
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)
    const all = await screen.findByRole('button', { name: 'Link all 3' })
    const card = all.closest('section')!
    expect(within(card).getByText(en.assistant.proposedLinks)).toBeInTheDocument()
    expect(within(card).getByText('he had let go already')).toBeInTheDocument()
    expect(within(card).queryByRole('checkbox')).toBeNull()

    await act(async () =>
      fireEvent.click(
        within(card).getByRole('button', { name: 'Link “gone for good” to “Paper Lanterns”' }),
      ),
    )
    await settled(client)
    await act(async () =>
      fireEvent.click(
        within(card).getByRole('button', { name: 'Not it: “gone for good” in “Ice drift”' }),
      ),
    )
    await settled(client)
    expect(backend.argsOf('answer_link')).toEqual([
      { messageId: MESSAGE, item: 'word:0:work:0', yes: true },
      { messageId: MESSAGE, item: 'word:0:work:1', yes: false },
    ])
    expect(backend.unanswered).toEqual([])
  })

  it('says what was answered, and links the rest', async () => {
    serve({ links: { 'word:0:work:0': 't-1', 'word:0:work:1': null } })
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)
    const rest = await screen.findByRole('button', { name: en.words.linkRest_one })
    const [linked, not] = within(rest.closest('section')!).getAllByRole('listitem')
    expect(linked).toHaveTextContent(en.words.linkedOne)
    expect(not).toHaveTextContent(en.words.notIt)
    expect(within(not!).queryByRole('button')).toBeNull()

    await act(async () => fireEvent.click(rest))
    await settled(client)
    // The core knows what was said, and keeps what is left.
    expect(backend.argsOf('apply_proposal')).toEqual([{ messageId: MESSAGE, overrides: null }])
  })

  it('counts the links made once all are answered', async () => {
    serve({
      links: { 'word:0:work:0': 't-1', 'word:0:work:1': null },
      applied: { message_id: MESSAGE, at: NOW, terms: ['t-2'], chosen: ['word:1:work:0'] },
    })
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)
    expect(await screen.findByText('2 links made.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.words.open })).toBeInTheDocument()
  })
})
