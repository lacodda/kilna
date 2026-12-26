import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Applied, Message } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { formatDay } from '@/lib/format'

/*
 * A package that changes a work's properties (v0.185, ADR 0105): each change
 * read as it is and as it would become, kept one by one, and what the agent
 * said that the space does not have named above it. Since v0.186 (ADR 0106)
 * a day in the plan is one of them, and a package names the stretches it
 * cuts and the ideas for the cover it brings.
 */

const CHAT = 'chat-props'
const MESSAGE = 'm-props'

let backend: Backend
let applied: Applied | null
/** What else the package holds, beside its changes. */
let more: Record<string, unknown>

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
        { property: 'plan', was: '2027-01-10' },
      ],
      properties_left_out: [
        {
          key: 'refusal.property.unknownMark',
          params: { mark: 'no-such-mark', known: 'working, priority' },
        },
      ],
      ...more,
    },
    ...(applied === null ? {} : { applied }),
  },
  created_at: NOW,
})

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  applied = null
  more = {}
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

    const apply = await screen.findByRole('button', { name: en.assistant.applyChanges })
    const card = apply.closest('section')!
    expect(card.textContent).toContain('Breaks under guitars → Breaks under drums')
    expect(card.textContent).toContain(en.assistant.property.starred)
    expect(card.textContent).toContain(
      `${formatDay('2027-01-10')} → ${en.assistant.property.unplanned}`,
    )
    expect(card.textContent).toContain(
      'Left out: There is no mark “no-such-mark” in this space; its marks are working, priority.',
    )
  })

  it('keeps only the ticked changes, by their place', async () => {
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)
    await screen.findByRole('button', { name: en.assistant.applyChanges })

    const star = screen.getByRole('checkbox', {
      name: en.assistant.keepProperty.replace('{{property}}', label('star')),
    })
    await act(async () => fireEvent.click(star))
    const part = screen.getByRole('button', {
      name: en.assistant.applyPackagePart.replace('{{n}}', '2').replace('{{total}}', '3'),
    })
    await act(async () => fireEvent.click(part))
    await settled(client)

    expect(backend.argsOf('apply_proposal')).toEqual([
      { messageId: MESSAGE, overrides: { items: ['property:0', 'property:2'] } },
    ])
  })

  it('once kept, strikes out the changes that were left and drops the boxes', async () => {
    applied = { message_id: MESSAGE, at: NOW, properties: [0] } as Applied
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)

    const title = (await screen.findByText('Breaks under drums')).parentElement!
    expect(title).toHaveTextContent('Breaks under guitars → Breaks under drums')
    const list = title.closest('ul')!
    expect(within(list).queryAllByRole('checkbox')).toEqual([])
    expect(title.parentElement!.className).not.toContain('line-through')
    const star = within(list).getByText(en.assistant.property.starred)
    expect(star.parentElement!.className).toContain('line-through')
  })
})

describe('a package that corrects a splice and picks a cover', () => {
  it('reads the stretches by their seconds and shows both pictures', async () => {
    const cut = { source_id: IDS.lab, source_title: 'Breaks under guitars' }
    more = {
      properties: [
        {
          property: 'cut',
          id: 'c-1',
          number: 1,
          was: { ...cut, starts_at: 12, ends_at: 41.5, label: 'the hook' },
          becomes: { ...cut, starts_at: 12, ends_at: 40, label: 'the hook' },
        },
        {
          property: 'cuts',
          was: [],
          becomes: [{ ...cut, starts_at: 5, ends_at: 25 }],
        },
        {
          property: 'source',
          was: { id: 'w-old', name: 'The first take' },
          becomes: { id: 'w-new', name: 'The second take' },
          cuts: [{ ...cut, starts_at: 5, ends_at: 25 }],
        },
        {
          property: 'cover',
          was: { name: 'covers/old.png', path: 'C:/kilna/Breaks/covers/old.png' },
          becomes: { name: 'covers/final.png', path: 'C:/kilna/Breaks/covers/final.png' },
        },
        { property: 'file', was: 'first.mp4', becomes: 'video/second.mp4', duration: 95 },
      ],
    }
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)

    const apply = await screen.findByRole('button', { name: en.assistant.applyChanges })
    const card = apply.closest('section')!
    expect(card.textContent).toContain('1. 0:12 - 0:41.5 · the hook → 0:12 - 0:40 · the hook')
    expect(card.textContent).toContain(`${en.assistant.property.none} → 0:05 - 0:25`)
    expect(card.textContent).toContain('covers/old.png → covers/final.png')
    expect(card.textContent).toContain('first.mp4 → video/second.mp4 (1:35)')
    expect(
      within(card)
        .getAllByRole('button', { name: /covers\// })
        .map((one) => one.getAttribute('aria-label')),
    ).toEqual(
      ['covers/old.png', 'covers/final.png'].map((name) =>
        en.picture.look.replace('{{name}}', name),
      ),
    )
  })
})

describe('a package that cuts a work and brings its cover', () => {
  it('says how many stretches it cuts and how many ideas it brings', async () => {
    more = {
      cuts: [
        { source_id: IDS.lab, source_title: 'Breaks under guitars', starts_at: 12, ends_at: 41.5 },
        { source_id: IDS.lab, source_title: 'Breaks under guitars', starts_at: 60, ends_at: 75 },
      ],
      ideas: [
        {
          source: 'ai',
          angle: 'wide',
          headline: '',
          concept: { idea: 'Low tide', scene: '', avoid: '' },
        },
      ],
    }
    const { client } = renderApp(`/works/${IDS.lab}/assistant`)
    await settled(client)

    const apply = await screen.findByRole('button', { name: en.assistant.applyPackage })
    const card = apply.closest('section')!
    expect(card.textContent).toContain(en.assistant.packageCuts_other.replace('{{count}}', '2'))
    expect(card.textContent).toContain(en.assistant.packageIdeas_one.replace('{{count}}', '1'))
  })
})
