import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { QueryClient } from '@tanstack/react-query'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Notice, ProposalReview, QueuedProposal } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The queue of proposals (v1.16): every space's, gone through one after
 * another, kept whole or by the ticked parts.
 */

const song: QueuedProposal = {
  space_id: 'here',
  message_id: 'm-song',
  chat_id: 'c-song',
  kind: 'work',
  work_id: IDS.song,
  about: 'Paper Lanterns',
  parts: ['Tags', 'Lyrics'],
  created_at: NOW,
}
const away: QueuedProposal = {
  space_id: 'north',
  space: 'North coast',
  message_id: 'm-away',
  chat_id: 'c-away',
  kind: 'reply',
  about: 'The keeper',
  parts: ['Reply 1', 'Reply 2'],
  created_at: NOW,
}

const reviews: Record<string, ProposalReview> = {
  'm-song': {
    plain: 'In “Paper Lanterns” only what is ticked below changes.',
    why: 'The chorus was too long',
    client: 'Claude Code',
    one_of: false,
    problems: [],
    parts: [
      { key: 'property:0', label: 'Tags', was: 'river', now: 'river, dusk', parts: [] },
      { key: 'version:0', label: 'Lyrics', was: 'one\ntwo', now: 'one\nthree', parts: [] },
    ],
  },
  'm-away': {
    plain: 'A reply is kept under the comment.',
    one_of: true,
    problems: [],
    parts: [
      { key: 'reply:0', label: 'Reply 1', now: 'Thank you.', parts: [] },
      { key: 'reply:1', label: 'Reply 2', now: 'Come back at dusk.', parts: [] },
    ],
  },
}

let backend: Backend
let queue: QueuedProposal[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  localStorage.clear()
  queue = [song, away]
  const answer = (id: unknown) => {
    queue = queue.filter((one) => one.message_id !== id)
  }
  backend = mockBackend({
    ...answersFor(studio()),
    proposal_queue: () => queue,
    review_proposal: ({ messageId }) => reviews[messageId as string],
    apply_proposal: ({ messageId }) => {
      answer(messageId)
      return { message_id: messageId as string, at: NOW } satisfies Partial<Applied>
    },
    dismiss_proposal: ({ messageId }) => {
      answer(messageId)
      return null
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open(path = '/proposals') {
  const view = renderApp(path)
  await read(view.client)
  return view
}

/** The list first, then what the open one says: two questions in a row. */
async function read(client: QueryClient) {
  await settled(client)
  await act(async () => undefined)
  await settled(client)
}

const button = (name: RegExp) => screen.getByRole('button', { name })
const press = (code: string) =>
  act(async () => {
    fireEvent.keyDown(document.activeElement ?? document.body, {
      code,
      key: code.replace('Key', '').toLowerCase(),
    })
  })

describe('the queue of proposals', () => {
  it('opens on the first, says what changes and why, and lists every space', async () => {
    await open()

    expect(screen.getByRole('heading', { name: 'Paper Lanterns' })).toBeInTheDocument()
    expect(screen.getByText(reviews['m-song']!.plain)).toBeInTheDocument()
    expect(screen.getByText('river, dusk')).toBeInTheDocument()
    expect(screen.getByText(/The chorus was too long/)).toBeInTheDocument()
    expect(screen.getByText(/2 wait for a decision · every space/)).toBeInTheDocument()
    expect(screen.getByText(/North coast/)).toBeInTheDocument()
    // A package for a work that is there is not a new work.
    expect(screen.getAllByText(en.assistant.proposed.package)).not.toHaveLength(0)
    expect(backend.unanswered).toEqual([])
  })

  it('accepts all of it, whole, and opens the next', async () => {
    const { client } = await open()

    await act(async () => fireEvent.click(button(/^Accept all/)))
    await read(client)

    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: 'm-song', overrides: null, space: 'here' },
    ])
    expect(screen.getByRole('heading', { name: 'The keeper' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Paper Lanterns' })).toBeNull()
  })

  it('accepts only what is ticked, and nothing when nothing is', async () => {
    const { client } = await open()

    fireEvent.click(screen.getByRole('checkbox', { name: 'Tags' }))
    expect(button(/^Accept the chosen: 1 of 2/)).toBeEnabled()
    fireEvent.click(screen.getByRole('checkbox', { name: 'Lyrics' }))
    expect(button(/^Nothing to accept/)).toBeDisabled()
    await press('KeyA')
    expect(backend.argsOf('apply_proposal')).toEqual([])

    fireEvent.click(screen.getByRole('checkbox', { name: 'Lyrics' }))
    await act(async () => fireEvent.click(button(/^Accept the chosen: 1 of 2/)))
    await read(client)
    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: 'm-song', overrides: { items: ['version:0'] }, space: 'here' },
    ])
  })

  it('answers a proposal of another space there, with the reply chosen', async () => {
    const { client } = await open('/proposals/m-away')

    fireEvent.click(screen.getByRole('radio', { name: 'Reply 2' }))
    await act(async () => fireEvent.click(button(/^Accept/)))
    await read(client)

    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: 'm-away', overrides: { items: ['reply:1'] }, space: 'north' },
    ])
    expect(backend.argsOf('open_space')).toEqual([])
    // Its chat is another space's: there is no way to it from here.
    expect(screen.getByRole('heading', { name: 'Paper Lanterns' })).toBeInTheDocument()
  })

  it('is gone through by the keyboard, a tick in hand', async () => {
    const { client } = await open()
    expect(screen.getByRole('checkbox', { name: 'Tags' })).toHaveFocus()

    await press('KeyJ')
    await read(client)
    expect(screen.getByRole('heading', { name: 'The keeper' })).toBeInTheDocument()
    await press('KeyK')
    await read(client)
    expect(screen.getByRole('heading', { name: 'Paper Lanterns' })).toBeInTheDocument()
    await press('KeyD')
    await read(client)
    expect(backend.argsOf('dismiss_proposal')).toEqual([{ messageId: 'm-song', space: 'here' }])
    await press('KeyA')
    await read(client)
    expect(screen.getByText(en.proposals.none)).toBeInTheDocument()
  })

  it('says that the one asked for is answered already', async () => {
    await open('/proposals/m-gone')
    expect(screen.getByText(en.proposals.answered)).toBeInTheDocument()
  })
})

describe('a proposal in the bell and the menu', () => {
  const notice: Notice = {
    id: 'north:m-away',
    source: 'proposals',
    group: 'waiting',
    screen: 'proposals',
    space_id: 'north',
    space: 'North coast',
    here: false,
    count: 1,
    fresh: 1,
    at: NOW,
    names: ['The keeper'],
    kind: 'reply',
    message_id: 'm-away',
    chat_id: 'c-away',
  }

  it('leads to the review without leaving the space, and is seen there', async () => {
    let notices = [notice]
    backend.answer('list_notices', () => notices)
    backend.answer('see_notices', () => {
      notices = [{ ...notice, fresh: 0 }]
      return null
    })
    const { client } = await open('/dashboard')

    const menu = screen.getByRole('navigation', { name: en.nav.screens })
    expect(within(menu).getByRole('link', { name: /Proposals.*1 waits/ })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${en.notices.title}`) }))
    await act(async () => fireEvent.click(screen.getByRole('button', { name: /The keeper/ })))
    await read(client)

    expect(screen.getByRole('heading', { name: 'The keeper' })).toBeInTheDocument()
    expect(backend.argsOf('open_space')).toEqual([])
    // Seen, it still waits: the menu goes on counting it.
    expect(within(menu).getByRole('link', { name: /Proposals.*1 waits/ })).toBeInTheDocument()
  })
})
