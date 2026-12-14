import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Message } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { textOf } from '@/features/assistant/ProposedProfile'

/*
 * Changes of the profile an agent proposed (v0.187, ADR 0107): each piece by
 * its path, read line by line against what it was; kept change by change as
 * one edit of the profile.
 */

const CHAT = 'chat-profile'
const MESSAGE = 'm-profile'

let backend: Backend
let applied: Applied | null

const message = (): Message => ({
  id: MESSAGE,
  chat_id: CHAT,
  role: 'assistant',
  body: 'Two changes of the profile.',
  meta: {
    proposal: {
      kind: 'profile',
      profile_id: IDS.profile,
      changes: [
        {
          path: 'prompts/critique/method',
          was: '# Critic\n\nRead the lines.',
          becomes: '# Critic\n\nRead every line aloud first.',
        },
        { path: 'marks/live-take', becomes: { key: 'live-take', label: { en: 'Live take' } } },
        { path: 'marks/redraw-cover', was: { key: 'redraw-cover' } },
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
  backend = mockBackend({
    ...answersFor(studio()),
    get_transcript: () => ({
      chat: {
        id: CHAT,
        profile_id: IDS.profile,
        work_id: IDS.song,
        title: 'Claude Code',
        session_id: null,
        created_at: NOW,
        updated_at: NOW,
      },
      messages: [message()],
    }),
    apply_proposal: ({ messageId }) =>
      ({ message_id: messageId as string, at: NOW, profile_changes: [0, 2] }) as Applied,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const box = (path: string) =>
  screen.getByRole('checkbox', { name: en.assistant.keepProfileChange.replace('{{path}}', path) })

describe('changes of the profile proposed in a chat', () => {
  it('reads each piece line by line, and names what is new and what goes', async () => {
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    const title = await screen.findByText(en.assistant.proposedProfile)
    const card = title.closest('section')!
    const method = within(card).getByText('prompts/critique/method').closest('li')!
    const lines = [...method.querySelectorAll('[data-change]')].map((line) => [
      line.getAttribute('data-change'),
      line.textContent?.trim(),
    ])
    expect(lines).toEqual([
      ['same', '# Critic'],
      ['same', ''],
      ['removed', '−Read the lines.'],
      ['added', '+Read every line aloud first.'],
    ])
    const added = within(card).getByText('marks/live-take').closest('li')!
    expect(added.textContent).toContain(en.assistant.profileAdded)
    expect(added.textContent).toContain('"label": {')
    const gone = within(card).getByText('marks/redraw-cover').closest('li')!
    expect(gone.textContent).toContain(en.assistant.profileTakenOut)
  })

  it('keeps only the ticked changes, by their place', async () => {
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)
    await screen.findByText(en.assistant.proposedProfile)

    await act(async () => fireEvent.click(box('marks/live-take')))
    const part = screen.getByRole('button', {
      name: en.assistant.keepNotes.replace('{{n}}', '2'),
    })
    await act(async () => fireEvent.click(part))
    await settled(client)

    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: MESSAGE, overrides: { items: ['change:0', 'change:2'] } },
    ])
  })

  it('once kept, strikes out the changes that were left and drops the boxes', async () => {
    applied = { message_id: MESSAGE, at: NOW, profile_changes: [0, 2] } as Applied
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    const left = await screen.findByText('marks/live-take')
    expect(left.className).toContain('line-through')
    expect(left.closest('li')!.querySelector('[data-change]')).toBeNull()
    expect(screen.getByText('prompts/critique/method').className).not.toContain('line-through')
    expect(screen.queryAllByRole('checkbox')).toEqual([])
  })
})

describe('a piece as text', () => {
  it('is a string as it is, and anything else a field to a line', () => {
    expect(textOf('# Method')).toBe('# Method')
    expect(textOf([{ time: '10:00' }])).toBe('[\n  {\n    "time": "10:00"\n  }\n]')
  })
})
