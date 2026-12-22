import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Message } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { formatDay } from '@/lib/format'

/*
 * A work an agent proposes for the trash (v0.250, ADR 0145): the card says
 * which and why, warns when kilna has it out, names what was made from it,
 * and leaves the work a press away - "entered twice" is checked by looking.
 */

const CHAT = 'chat-discard'
const MESSAGE = 'm-discard'

let backend: Backend
let applied: Applied | null
let more: Record<string, unknown>
let meta: Record<string, unknown>

const message = (): Message => ({
  id: MESSAGE,
  chat_id: CHAT,
  role: 'assistant',
  body: 'Entered twice.',
  meta: {
    proposal: {
      kind: 'discard',
      work_id: IDS.song,
      work_title: 'Paper Lanterns',
      work_kind: 'song',
      reason: 'The same song is in the space under its other name.',
      ...more,
    },
    ...(applied === null ? {} : { applied }),
    ...meta,
  } as Message['meta'],
  created_at: NOW,
})

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  applied = null
  more = {}
  meta = {}
  const workspace = studio()
  workspace.chats.push({
    id: CHAT,
    work_id: IDS.lab,
    work_title: 'Breaks under guitars',
    title: 'Claude Code',
    first_prompt: 'Entered twice',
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
      ({ message_id: messageId as string, at: NOW, discarded: ['d-1'] }) as Applied,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function card() {
  const { client } = renderApp(`/works/${IDS.lab}/assistant`)
  await settled(client)
  const title = await screen.findByText(en.assistant.discard.title)
  return { client, card: title.closest('section')! }
}

describe('a work proposed for the trash', () => {
  it('says which and why, and moves it on one press', async () => {
    const { client, card: shown } = await card()
    expect(within(shown).getByText('Paper Lanterns')).toBeInTheDocument()
    expect(
      within(shown).getByText('The same song is in the space under its other name.'),
    ).toBeInTheDocument()
    expect(within(shown).getByRole('button', { name: en.assistant.openWork })).toBeInTheDocument()
    // Nothing to weigh, nothing said.
    expect(within(shown).queryByText(/kilna has it out/)).toBeNull()
    expect(within(shown).queryByRole('button', { name: en.assistant.discard.openLink })).toBeNull()

    await act(async () =>
      fireEvent.click(within(shown).getByRole('button', { name: en.assistant.discard.apply })),
    )
    await settled(client)
    expect(backend.argsOf('apply_proposal')).toEqual([{ messageId: MESSAGE, overrides: null }])
    expect(backend.unanswered).toEqual([])
  })

  it('warns of one kilna has out, with its link and what was made from it', async () => {
    more = {
      out_on: '2027-01-10',
      url: 'https://youtu.be/aaaaaaaaaaa',
      source_of: ['Paper Lanterns - the clip', 'Paper Lanterns - short'],
    }
    const { card: shown } = await card()
    expect(
      within(shown).getByText(
        en.assistant.discard.isOut.replace('{{day}}', formatDay('2027-01-10')),
      ),
    ).toBeInTheDocument()
    expect(
      within(shown).getByText(
        en.assistant.discard.sourceOf.replace(
          '{{titles}}',
          'Paper Lanterns - the clip, Paper Lanterns - short',
        ),
      ),
    ).toBeInTheDocument()
    expect(
      within(shown).getByRole('button', { name: en.assistant.discard.openLink }),
    ).toBeInTheDocument()
  })

  it('says it was taken back by the agent, and why, and asks nothing (v1.22)', async () => {
    meta = { dismissed: NOW, withdrawn: 'It was the wrong one' }
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)
    expect(
      await screen.findByText(`${en.assistant.withdrawnMark}: It was the wrong one`),
    ).toBeVisible()
    expect(screen.queryByText(en.assistant.dismissedMark)).toBeNull()
  })

  it('once moved, leads to the trash rather than to a work that is gone', async () => {
    applied = { message_id: MESSAGE, at: NOW, discarded: ['d-1'] } as Applied
    const { card: shown } = await card()
    expect(within(shown).getByText(en.assistant.discard.mark)).toBeInTheDocument()
    expect(
      within(shown).getByRole('button', { name: en.assistant.discard.openTrash }),
    ).toBeInTheDocument()
    expect(within(shown).queryByRole('button', { name: en.assistant.openWork })).toBeNull()
  })
})
