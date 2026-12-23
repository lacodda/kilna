import { beforeEach, describe, expect, it } from 'vitest'
import { screen, within } from '@testing-library/react'
import type { Message } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What a run of research read (v1.36): the pages it opened are under its
 * answer, and so is a proof it gave without opening the page.
 */

const CHAT = 'chat-cards'

const message: Message = {
  id: 'm-cards',
  chat_id: CHAT,
  role: 'assistant',
  body: 'Two works.',
  meta: {
    proposal: {
      kind: 'cards',
      work_id: IDS.song,
      board: 'research',
      cards: [{ kind: 'work', topic: '', source: 'ai', fields: { why: 'two friends drift' } }],
      pages: ['https://example.org/joy', 'https://example.org/old-maps'],
      unopened: ['https://example.org/elsewhere'],
    },
    applied: { message_id: 'm-cards', at: NOW },
  } as unknown as Message['meta'],
  created_at: NOW,
}

beforeEach(() => {
  const workspace = studio()
  workspace.chats.push({
    id: CHAT,
    work_id: IDS.lab,
    work_title: 'Breaks under guitars',
    title: 'Claude Code',
    first_prompt: 'Research',
    cost_usd: 0,
    updated_at: NOW,
  })
  mockBackend({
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
      messages: [message],
    }),
  })
})

describe('the cards a run of research put on the board', () => {
  it('says which pages it opened, and which proof it did not', async () => {
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)
    const list = (await screen.findByText(en.board.pages_other.replace('{{count}}', '2'))).closest(
      'details',
    )!
    expect(within(list).getAllByRole('link', { hidden: true })).toHaveLength(2)
    expect(
      screen.getByText(en.board.unopened.replace('{{url}}', 'https://example.org/elsewhere')),
    ).toBeVisible()
  })
})
