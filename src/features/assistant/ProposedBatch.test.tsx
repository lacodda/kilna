import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Applied, BatchedProposal, Message } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Many proposals an agent made in one pass (v0.184, ADR 0104): one card,
 * read by work and counted by kind, kept whole or item by item - an item, or
 * every item of a work, left out with its box.
 */

const CHAT = 'chat-agent'
const MESSAGE = 'm-batch'

const ITEMS: BatchedProposal[] = [
  {
    work_id: 'w-harbour',
    work_title: 'Harbour lights',
    tool: 'propose_note',
    proposal: { kind: 'note' } as BatchedProposal['proposal'],
    body: 'The gull is the second voice.',
  },
  {
    work_id: 'w-lighthouse',
    work_title: 'Lighthouse',
    tool: 'propose_version',
    proposal: { kind: 'version', role: 'lyrics' },
    body: 'a line\nanother',
    note: 'Tighter chorus',
  },
  {
    work_id: 'w-harbour',
    work_title: 'Harbour lights',
    tool: 'propose_note',
    proposal: { kind: 'note' } as BatchedProposal['proposal'],
    body: 'Rain on the second verse.',
  },
  {
    tool: 'propose_note',
    proposal: { kind: 'note' } as BatchedProposal['proposal'],
    body: 'A thought on nothing',
  },
]

let backend: Backend

function serve(applied?: Applied, items = ITEMS) {
  const proposal = { kind: 'batch', items }
  const message: Message = {
    id: MESSAGE,
    chat_id: CHAT,
    role: 'assistant',
    body: 'A batch.',
    meta: (applied === undefined
      ? { proposal }
      : { proposal, applied }) as unknown as Message['meta'],
    created_at: NOW,
  }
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
      messages: [message],
    }),
    apply_proposal: ({ messageId }) =>
      ({ message_id: messageId as string, at: NOW, batch_items: [1, 3] }) as Applied,
  })
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('a batch of proposals', () => {
  it('reads by work, counts by kind, and keeps only what is ticked', async () => {
    serve()
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    const take = await screen.findByRole('button', { name: en.assistant.keepBatchAll })
    const card = take.closest('section')!
    // Counted by kind across the top, over the works it is on.
    expect(
      within(card).getByText(
        `${en.assistant.batchKind.note} ×3 · ${en.assistant.batchKind.version} ×1`,
      ),
    ).toBeInTheDocument()
    expect(
      within(card).getByText(en.assistant.batchWorks_other.replace('{{count}}', '2')),
    ).toBeInTheDocument()
    // Each work once, its items under it; the items on no work together.
    expect(within(card).getAllByText('Harbour lights')).toHaveLength(1)
    expect(within(card).getByText(en.assistant.batchNoWork)).toBeInTheDocument()
    expect(within(card).getByText('Tighter chorus')).toBeInTheDocument()

    // A whole work left out, by its own box: both of its notes.
    fireEvent.click(
      within(card).getByRole('checkbox', {
        name: en.assistant.keepBatchWork.replace('{{title}}', 'Harbour lights'),
      }),
    )
    fireEvent.click(
      within(card).getByRole('button', { name: en.assistant.keepBatch.replace('{{n}}', '2') }),
    )
    await waitFor(() => expect(backend.argsOf('apply_proposal')).toHaveLength(1))
    expect(backend.argsOf('apply_proposal')[0]).toMatchObject({
      messageId: MESSAGE,
      overrides: { items: ['item:1', 'item:3'] },
    })
  })

  it('says what becomes of a field, and that a work for the trash is out', async () => {
    serve(undefined, [
      {
        work_id: 'w-harbour',
        work_title: 'Harbour lights',
        tool: 'propose_release',
        proposal: { kind: 'release' } as BatchedProposal['proposal'],
        body: '**Title**\n\n_cleared_',
      },
      {
        work_id: 'w-lighthouse',
        work_title: 'Lighthouse',
        tool: 'propose_discard',
        proposal: {
          kind: 'discard',
          work_id: 'w-lighthouse',
          work_title: 'Lighthouse',
          work_kind: 'song',
          reason: 'Entered twice.',
          out_on: '2026-03-04',
        },
        body: 'Entered twice.',
      },
    ])
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    const take = await screen.findByRole('button', { name: en.assistant.keepBatchAll })
    const card = within(take.closest('section')!)
    expect(card.getByText('Title: cleared')).toBeInTheDocument()
    expect(card.getByText('Entered twice.')).toBeInTheDocument()
    expect(
      card.getByText(en.assistant.discard.isOut.replace('{{day}}', formatDay('2026-03-04'))),
    ).toBeInTheDocument()
  })

  it('is kept whole when every box stays ticked', async () => {
    serve()
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    fireEvent.click(await screen.findByRole('button', { name: en.assistant.keepBatchAll }))
    await waitFor(() => expect(backend.argsOf('apply_proposal')).toHaveLength(1))
    expect(backend.argsOf('apply_proposal')[0]).toMatchObject({ messageId: MESSAGE })
    // Whole: no items named, as for every kind kept whole.
    expect(backend.argsOf('apply_proposal')[0]?.overrides ?? null).toBeNull()
  })

  it('says once kept how many were, and strikes out what was left', async () => {
    serve({ message_id: MESSAGE, at: NOW, batch_items: [1, 3] })
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    expect(
      await screen.findByText(en.assistant.batchKeptMark.replace('{{count}}', '2')),
    ).toBeInTheDocument()
    expect(screen.queryByRole('checkbox')).toBeNull()
    const left = screen.getByText('The gull is the second voice.').closest('span.line-through')
    expect(left).not.toBeNull()
    const kept = screen.getByText('a line').closest('span.line-through')
    expect(kept).toBeNull()
  })
})
