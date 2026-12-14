import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Message } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A package that changes a work's properties (v0.185, ADR 0105): each change
 * read as it is and as it would become, kept one by one, and what the agent
 * said that the space does not have named above it.
 */

const CHAT = 'chat-props'
const MESSAGE = 'm-props'

let backend: Backend
let applied: Applied | null

const message = (): Message => ({
  id: MESSAGE,
  chat_id: CHAT,
  role: 'assistant',
  body: 'Changes for the experiment.',
  meta: {
    proposal: {
      kind: 'work',
      properties: [
        { property: 'title', was: 'Breaks under guitars', becomes: 'Breaks under drums' },
        { property: 'star', was: false, becomes: true },
      ],
      properties_left_out: [
        {
          key: 'refusal.property.unknownMark',
          params: { mark: 'no-such-mark', known: 'working, priority' },
        },
      ],
    },
    ...(applied === null ? {} : { applied }),
  },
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
    first_prompt: 'Changes for the experiment',
    cost_usd: 0,
    updated_at: NOW,
  })
  backend = mockBackend({
    ...answersFor(workspace),
    get_transcript: () => ({
      chat: {
        id: CHAT,
        profile_id: IDS.profile,
        work_id: IDS.lab,
        title: 'Claude Code',
        session_id: null,
        created_at: NOW,
        updated_at: NOW,
      },
      messages: [message()],
    }),
    apply_proposal: ({ messageId }) => ({ message_id: messageId as string, at: NOW }) as Applied,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const label = (key: 'title' | 'star') => en.assistant.property[key]

describe('a package that changes a work', () => {
  it('reads each change as it is and would become, and names what was left out', async () => {
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)

    const apply = await screen.findByRole('button', { name: en.assistant.applyPackage })
    const card = apply.closest('section')!
    expect(card.textContent).toContain('Breaks under guitars → Breaks under drums')
    expect(card.textContent).toContain(en.assistant.property.starred)
    expect(card.textContent).toContain(
      'Left out: There is no mark “no-such-mark” in this space; its marks are working, priority.',
    )
  })

  it('keeps only the ticked changes, by their place', async () => {
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)
    await screen.findByRole('button', { name: en.assistant.applyPackage })

    const star = screen.getByRole('checkbox', {
      name: en.assistant.keepProperty.replace('{{property}}', label('star')),
    })
    await act(async () => fireEvent.click(star))
    const part = screen.getByRole('button', {
      name: en.assistant.applyPackagePart.replace('{{n}}', '1').replace('{{total}}', '2'),
    })
    await act(async () => fireEvent.click(part))
    await settled(client)

    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: MESSAGE, overrides: { items: ['property:0'] } },
    ])
  })

  it('once kept, strikes out the changes that were left and drops the boxes', async () => {
    applied = { message_id: MESSAGE, at: NOW, properties: [0] } as Applied
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)

    const title = await screen.findByText('Breaks under guitars → Breaks under drums')
    const list = title.closest('ul')!
    expect(within(list).queryAllByRole('checkbox')).toEqual([])
    expect(title.parentElement!.className).not.toContain('line-through')
    const star = within(list).getByText(en.assistant.property.starred)
    expect(star.parentElement!.className).toContain('line-through')
  })
})
