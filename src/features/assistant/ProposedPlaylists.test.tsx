import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Message, ProposedPlaylist } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Playlists an agent proposes (v0.252, ADR 0147): one card for all of them,
 * kept whole or down to a release.
 */

const CHAT = 'chat-playlists'
const MESSAGE = 'm-playlists'
const words = en.assistant.playlists

let backend: Backend
let applied: Applied | null

const songs = (from: number, count: number) =>
  Array.from({ length: count }, (_, at) => ({
    release_id: `r-${String(from + at)}`,
    work_id: `w-${String(from + at)}`,
    title: `Song ${String(from + at)}`,
    day: '2026-08-01',
  }))

const PLAYLISTS: ProposedPlaylist[] = [
  {
    title: 'First Light',
    becomes: { title: 'First Light', topic: 'By mood', hashtags: ['dawn'] },
    add: songs(1, 8),
  },
  {
    playlist_id: IDS.playlist,
    title: 'Night Roads',
    becomes: { rule: 'Slow, after dark, no drums.' },
    was: { rule: 'Slow, after dark.' },
    remove: songs(20, 1),
    by_hand: songs(30, 2),
  },
]

const message = (): Message => ({
  id: MESSAGE,
  chat_id: CHAT,
  role: 'assistant',
  body: 'Sorted.',
  meta: {
    proposal: { kind: 'playlists', package: { playlists: PLAYLISTS, dropped: [] } },
    ...(applied === null ? {} : { applied }),
  } as Message['meta'],
  created_at: NOW,
})

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  applied = null
  const workspace = studio()
  workspace.chats.push({
    id: CHAT,
    work_id: IDS.lab,
    work_title: 'Breaks under guitars',
    title: 'Claude Code',
    first_prompt: 'Sort the playlists',
    cost_usd: 0,
    updated_at: NOW,
  })
  backend = mockBackend({
    ...answersFor(workspace),
    get_transcript: () => ({
      chat: {
        id: CHAT,
        profile_id: IDS.profile,
        work_id: null,
        title: 'Claude Code',
        session_id: null,
        created_at: NOW,
        updated_at: NOW,
      },
      messages: [message()],
    }),
    apply_proposal: ({ messageId }) =>
      ({ message_id: messageId as string, at: NOW, playlists: ['pl-new'] }) as Applied,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function card() {
  const { client } = renderApp(`/works/${IDS.lab}/assistant`)
  await settled(client)
  const title = await screen.findByText(words.title)
  return { client, card: title.closest('section')! }
}

describe('proposed playlists', () => {
  it('say what is new, what changes and what goes where, and are kept whole', async () => {
    const { client, card: shown } = await card()
    const made = within(shown).getByRole('listitem', { name: 'First Light' })
    expect(within(made).getByText(words.isNew)).toBeInTheDocument()
    expect(made).toHaveTextContent('By mood')
    expect(made).toHaveTextContent('#dawn')
    // The first six, and the rest asked for.
    expect(within(made).queryByText('Song 8')).toBeNull()
    fireEvent.click(within(made).getByRole('button', { name: '2 more' }))
    expect(within(made).getByText('Song 8')).toBeInTheDocument()

    const changed = within(shown).getByRole('listitem', { name: 'Night Roads' })
    expect(changed).toHaveTextContent('Slow, after dark.Slow, after dark, no drums.')
    expect(changed).toHaveTextContent('Song 30 · Song 31')
    expect(within(changed).getByRole('region', { name: 'Comes out: 1' })).toBeInTheDocument()

    await act(async () =>
      fireEvent.click(within(shown).getByRole('button', { name: words.keepAll })),
    )
    await settled(client)
    expect(backend.argsOf('apply_proposal')).toEqual([{ messageId: MESSAGE, overrides: null }])
    expect(backend.unanswered).toEqual([])
  })

  it('are kept without a song in the wrong place, or without one of them', async () => {
    const { client, card: shown } = await card()
    const made = within(shown).getByRole('listitem', { name: 'First Light' })
    const whole = within(made).getByRole('checkbox', { name: 'Keep “First Light”' })
    fireEvent.click(within(made).getByRole('checkbox', { name: 'Keep “Song 3”' }))
    expect(whole).toHaveAttribute('aria-checked', 'mixed')
    fireEvent.click(within(shown).getByRole('checkbox', { name: 'Keep “Night Roads”' }))

    await act(async () =>
      fireEvent.click(within(shown).getByRole('button', { name: words.keepTicked })),
    )
    await settled(client)
    const items = ['playlist:0', ...[0, 1, 3, 4, 5, 6, 7].map((at) => `add:0:${String(at)}`)]
    expect(backend.argsOf('apply_proposal')).toEqual([{ messageId: MESSAGE, overrides: { items } }])
  })

  it('have nothing to keep with every box cleared', async () => {
    const { card: shown } = await card()
    for (const title of ['First Light', 'Night Roads']) {
      fireEvent.click(within(shown).getByRole('checkbox', { name: `Keep “${title}”` }))
    }
    expect(within(shown).getByRole('button', { name: words.keepTicked })).toBeDisabled()
  })

  it('once kept, show what was left out struck through, and lead to them', async () => {
    applied = {
      message_id: MESSAGE,
      at: NOW,
      playlists: ['pl-new'],
      chosen: ['playlist:0', 'add:0:0'],
    } as Applied
    const { card: shown } = await card()
    expect(within(shown).getByText(words.mark)).toBeInTheDocument()
    expect(within(shown).queryByRole('checkbox')).toBeNull()
    expect(within(shown).getByRole('button', { name: en.playlists.open })).toBeInTheDocument()
    expect(within(shown).getByText('Song 2').closest('.line-through')).not.toBeNull()
    expect(within(shown).getByText('Song 1').closest('.line-through')).toBeNull()
  })
})
