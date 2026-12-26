import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Message, Run } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The assistant as one surface (v0.81): the card's tab and the dock draw the same chats and the same conversation, a proposal is
 * answered from its card - applied or turned down - and what can be done with
 * an answer is in its menu rather than a row of buttons under it.
 */

const CHAT = 'chat-lanterns'
const ASKED: Message = {
  id: 'm-ask',
  chat_id: CHAT,
  role: 'user',
  body: 'Tighten the chorus',
  meta: {},
  created_at: NOW,
}

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  backend = mockBackend(answersFor(studio()))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** The chat of the studio, answered with `answer` and whatever it carries. */
function transcriptWith(answer: Message) {
  return () => ({
    chat: {
      id: CHAT,
      profile_id: IDS.profile,
      work_id: IDS.song,
      title: 'Tighten the chorus',
      session_id: null,
      created_at: NOW,
      updated_at: NOW,
    },
    messages: [ASKED, answer],
  })
}

async function openTab() {
  const { client } = renderApp(`/works/${IDS.song}/assistant`)
  await settled(client)
  await screen.findByText('Tighten the chorus', { selector: 'p' })
  return client
}

describe('a proposal', () => {
  it('is turned down from its card, and the card says so instead of offering it again', async () => {
    let dismissed: string | null = null
    backend.answer('get_transcript', () =>
      transcriptWith({
        id: 'm-score',
        chat_id: CHAT,
        role: 'assistant',
        body: 'The hook holds; the verse sags.',
        meta: {
          proposal: { kind: 'score', axes: { hook: 8, lyrics: 6 } },
          ...(dismissed === null ? {} : { dismissed }),
        },
        created_at: NOW,
      })(),
    )
    backend.answer('dismiss_proposal', () => {
      dismissed = NOW
    })
    const client = await openTab()

    const apply = await screen.findByRole('button', { name: en.assistant.scoreApply })
    const card = apply.closest('section')!
    // The total the score screen would show for these marks, from the
    // profile's weights: (0.8 * 2 + 0.6 * 1.5) / 3.5.
    expect(within(card).getByText('71.4')).toBeInTheDocument()

    await act(async () =>
      fireEvent.click(within(card).getByRole('button', { name: en.assistant.dismiss })),
    )
    await settled(client)

    expect(backend.argsOf('dismiss_proposal')).toEqual([{ messageId: 'm-score' }])
    expect(await screen.findByText(en.assistant.dismissedMark)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: en.assistant.scoreApply })).toBeNull()
    expect(backend.unanswered).toEqual([])
  })
})

describe('a proposed version', () => {
  const proposed = (from?: string) =>
    transcriptWith({
      id: 'm-version',
      chat_id: CHAT,
      role: 'assistant',
      body: 'Cut the second line; the hook lands sooner.',
      meta: {
        proposal: { kind: 'version', role: 'lyrics', ...(from === undefined ? {} : { from }) },
      },
      created_at: NOW,
    })

  it('says on its card what it changes, the lines behind a press', async () => {
    backend.answer('get_transcript', proposed())
    await openTab()

    const diff = await screen.findByRole('group', { name: en.assistant.diffLabel })
    expect(within(diff).getByText('Against revision 2 · Second pass')).toBeInTheDocument()
    expect(within(diff).getByText('1 line in · 6 lines out')).toBeInTheDocument()
    expect(diff).not.toHaveAttribute('open')
    expect(diff.querySelectorAll('[data-change="removed"]')).toHaveLength(6)
  })

  it('is held against the version the agent says it rewrote, in the dialog too', async () => {
    backend.answer('get_transcript', proposed(IDS.lyricsFirst))
    await openTab()

    const diff = await screen.findByRole('group', { name: en.assistant.diffLabel })
    expect(within(diff).getByText(/^Against revision 1/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: en.assistant.insertChoose }))
    const dialog = await screen.findByRole('dialog')
    expect(await within(dialog).findByText(/^Against revision 1/)).toBeInTheDocument()
  })
})

describe('an answer', () => {
  it('holds what can be done with it in its menu, not in a row of buttons', async () => {
    await openTab()

    const answer = (await screen.findByText('Cut the second line; the hook lands sooner.')).closest(
      'li',
    )!
    expect(within(answer).queryByRole('button', { name: en.assistant.insert })).toBeNull()
    expect(within(answer).queryByRole('button', { name: en.assistant.keepAsNote })).toBeNull()

    fireEvent.click(within(answer).getByRole('button', { name: en.assistant.answerMenu }))
    const menu = await screen.findByRole('menu')
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((item) => item.textContent),
    ).toEqual([en.assistant.insert, en.assistant.keepAsNote, en.assistant.copy])
  })
})

describe('a star', () => {
  const ANSWER: Message = {
    id: 'm-answer',
    chat_id: CHAT,
    role: 'assistant',
    body: 'Cut the second line; the hook lands sooner.',
    meta: {},
    created_at: NOW,
  }

  it('goes on an answer at its foot, and the starred list opens the chat on it', async () => {
    let starredAt: string | undefined
    backend.answer('get_transcript', () =>
      transcriptWith(starredAt === undefined ? ANSWER : { ...ANSWER, starred_at: starredAt })(),
    )
    backend.answer('star_answer', ({ starred }) => {
      starredAt = starred === true ? NOW : undefined
      return starredAt ?? null
    })
    backend.answer('starred_answers', () => [
      {
        message_id: ANSWER.id,
        chat_id: CHAT,
        chat_title: 'Tighten the chorus',
        work_id: IDS.song,
        excerpt: ANSWER.body,
        created_at: NOW,
        starred_at: NOW,
      },
    ])
    const client = await openTab()

    const answer = (await screen.findByText(ANSWER.body)).closest('li')!
    await act(async () =>
      fireEvent.click(within(answer).getByRole('button', { name: en.assistant.star })),
    )
    await settled(client)

    expect(backend.argsOf('star_answer')).toEqual([{ messageId: 'm-answer', starred: true }])
    expect(
      await screen.findByRole('button', { name: en.assistant.unstar, pressed: true }),
    ).toBeInTheDocument()

    // The list takes the conversation's place on the tab, and gives it back
    // opened on the answer.
    await act(async () =>
      fireEvent.click(screen.getByRole('button', { name: en.assistant.starredTitle })),
    )
    await settled(client)
    expect(backend.argsOf('starred_answers')).toEqual([{ workId: IDS.song }])
    const row = await screen.findByRole('button', { name: new RegExp(ANSWER.body) })
    await act(async () => fireEvent.click(row))
    await settled(client)

    const opened = document.getElementById('answer-m-answer')
    expect(opened).not.toBeNull()
    expect(opened!.querySelector('.outline-accent')).not.toBeNull()
    expect(screen.queryByRole('button', { name: new RegExp(ANSWER.body) })).toBeNull()
  })
})

describe('inserting an answer', () => {
  it('shows what it changes against the version it would follow', async () => {
    const client = await openTab()

    const answer = (await screen.findByText('Cut the second line; the hook lands sooner.')).closest(
      'li',
    )!
    fireEvent.click(within(answer).getByRole('button', { name: en.assistant.answerMenu }))
    const menu = await screen.findByRole('menu')
    await act(async () =>
      fireEvent.click(within(menu).getByRole('menuitem', { name: en.assistant.insert })),
    )
    await settled(client)

    const diff = await screen.findByRole('region', { name: en.assistant.diffLabel })
    // The lyric the song stands on now: revision 2, "Second pass".
    expect(within(diff).getByText('Against revision 2 · Second pass')).toBeInTheDocument()
    expect(within(diff).getByText('1 line in · 6 lines out')).toBeInTheDocument()
    const added = diff.querySelectorAll('[data-change="added"]')
    expect([...added].map((line) => line.textContent?.slice(1).trim())).toEqual([
      'Cut the second line; the hook lands sooner.',
    ])
    expect(diff.querySelectorAll('[data-change="removed"]')).toHaveLength(6)
  })
})

describe('a chat saved as Markdown', () => {
  it('is written where the person picks, under the name the export gives it', async () => {
    backend.answer('chat_markdown', () => ({
      fileName: 'Tighten the chorus-chat.md',
      markdown: '# Tighten the chorus',
    }))
    backend.answer('plugin:dialog|save', () => 'C:/notes/chorus.md')
    backend.answer('write_text_file', ({ path }) => path)
    const client = await openTab()

    fireEvent.click(screen.getByRole('button', { name: en.assistant.chatMenu }))
    const menu = await screen.findByRole('menu')
    await act(async () =>
      fireEvent.click(within(menu).getByRole('menuitem', { name: en.assistant.saveMarkdown })),
    )
    await settled(client)

    expect(backend.argsOf('chat_markdown')).toEqual([{ chatId: CHAT }])
    expect(backend.argsOf('write_text_file')).toEqual([
      { path: 'C:/notes/chorus.md', text: '# Tighten the chorus' },
    ])
  })
})

describe('the composer', () => {
  it("fills the box from the profile's actions rather than sending", async () => {
    backend.answer('render_prompt', () => 'What does the chorus promise?')
    const client = await openTab()

    fireEvent.click(screen.getByRole('button', { name: en.assistant.paletteLabel }))
    const menu = await screen.findByRole('menu')
    await act(async () => fireEvent.click(within(menu).getAllByRole('menuitem')[0]!))
    await settled(client)

    expect(screen.getByRole('textbox', { name: en.assistant.placeholder })).toHaveValue(
      'What does the chorus promise?',
    )
    expect(backend.argsOf('start_run')).toEqual([])
  })

  it('says which action wrote what is sent, and claims nothing it did not write', async () => {
    backend.answer('render_prompt', () => 'What does the chorus promise?')
    backend.answer('start_run', () => ({
      id: 'run-2',
      chat_id: CHAT,
      prompt: '',
      state: 'running',
      events: [],
      started_at: NOW,
    }))
    const client = await openTab()
    const box = () => screen.getByRole('textbox', { name: en.assistant.placeholder })
    const send = async (edit: string) => {
      fireEvent.click(screen.getByRole('button', { name: en.assistant.paletteLabel }))
      const menu = await screen.findByRole('menu')
      await act(async () => fireEvent.click(within(menu).getAllByRole('menuitem')[0]!))
      await settled(client)
      if (edit !== '') fireEvent.change(box(), { target: { value: edit } })
      await act(async () => fireEvent.keyDown(box(), { key: 'Enter' }))
      await settled(client)
    }

    await send('')
    await send('What does the bridge promise?')
    const [first, second] = backend.argsOf('start_run') as { prompt: string; action?: string }[]
    expect(first?.action).toEqual(expect.any(String))
    expect(second).toEqual({ chatId: CHAT, prompt: 'What does the bridge promise?' })
  })

  it('stops the run in flight from beside the send', async () => {
    const going: Run = {
      id: 'run-1',
      chat_id: CHAT,
      prompt: 'Tighten the chorus',
      state: 'running',
      events: [{ kind: 'tool', name: 'Read', detail: 'the lyric' }],
      started_at: NOW,
    }
    backend.answer('list_runs', () => [going])
    backend.answer('cancel_run', () => null)
    const client = await openTab()

    // What the run did on the way, as a line of its own.
    expect(screen.getByText('Read · the lyric')).toBeInTheDocument()
    await act(async () =>
      fireEvent.click(screen.getByRole('button', { name: en.assistant.cancel })),
    )
    await settled(client)

    expect(backend.argsOf('cancel_run')).toEqual([{ id: 'run-1' }])
  })
})

describe('what goes with a question', () => {
  const started: Run = {
    id: 'run-2',
    chat_id: CHAT,
    prompt: '',
    state: 'running',
    events: [],
    started_at: NOW,
  }
  beforeEach(() => {
    backend.answer('question_sight', () => ({
      always: 60,
      parts: [
        { key: 'text', role: 'lyrics', revision: 2, count: 742, tokens: 380 },
        { key: 'methods', count: 19, tokens: 700 },
        { key: 'role:style', role: 'style', tokens: 90 },
        { key: 'collection', count: 9, tokens: 3420 },
      ],
      usual: ['text', 'methods'],
    }))
    backend.answer('start_run', () => started)
  })

  it('is said over the box, and is the person’s to change', async () => {
    const client = await openTab()
    const row = await screen.findByRole('group', { name: en.assistant.told.title })
    const part = (name: RegExp) => within(row).getByRole('button', { name })
    expect(part(/^Lyrics · v2 742$/)).toHaveAttribute('aria-pressed', 'true')
    expect(part(/^Methods 19$/)).toHaveAttribute('aria-pressed', 'true')
    expect(part(/^Beside it in the collection 9$/)).toHaveAttribute('aria-pressed', 'false')
    expect(screen.getByText('about 1,100 tokens')).toBeInTheDocument()

    fireEvent.click(part(/^Methods/))
    fireEvent.click(part(/^Beside it/))
    expect(screen.getByText('about 3,900 tokens')).toBeInTheDocument()

    const box = screen.getByRole('textbox', { name: en.assistant.placeholder })
    fireEvent.change(box, { target: { value: 'Does it repeat the others?' } })
    await act(async () => fireEvent.keyDown(box, { key: 'Enter' }))
    await settled(client)
    expect(backend.argsOf('start_run')).toEqual([
      { chatId: CHAT, prompt: 'Does it repeat the others?', told: ['text', 'collection'] },
    ])
  })

  it('is not asked in the chat of an action, whose message says it', async () => {
    const answered = transcriptWith({
      id: 'm-answer',
      chat_id: CHAT,
      role: 'assistant',
      body: 'It drifts',
      meta: {},
      created_at: NOW,
    })()
    backend.answer('get_transcript', () => ({
      ...answered,
      chat: { ...answered.chat, action: 'critique' },
    }))
    await openTab()
    expect(screen.queryByRole('group', { name: en.assistant.told.title })).toBeNull()
  })

  it('leaves a line of the methods that were read', async () => {
    const action = studio().profile.config.prompts[0]!
    backend.answer('list_runs', () => [
      {
        ...started,
        prompt: 'Tighten the chorus',
        events: [
          { kind: 'tool', name: 'Skill', detail: `kilna:${action.key}` },
          { kind: 'tool', name: 'Skill', detail: 'somebody:else' },
        ],
      } satisfies Run,
    ])
    await openTab()
    expect(await screen.findByText(/^Read the method: /)).toBeInTheDocument()
  })
})

describe('the workings of an exchange', () => {
  const finished: Run = {
    id: 'run-1',
    chat_id: CHAT,
    prompt: 'You are a strict editor',
    state: 'done',
    events: [
      { kind: 'tool', name: 'Read', detail: 'the lyric' },
      { kind: 'tool', name: 'Grep', detail: 'the hook' },
      { kind: 'finished', body: 'It drifts' },
    ],
    started_at: NOW,
  }
  const asked = (meta: Message['meta']): Message => ({
    ...ASKED,
    body: 'You are a strict editor',
    meta: { run_id: 'run-1', ...meta },
  })
  const show = (question: Message) => {
    backend.answer('list_runs', () => [finished])
    backend.answer('get_transcript', () => ({ chat: { id: CHAT }, messages: [question] }))
  }
  const openTab = async () => {
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)
    await screen.findByRole('button', { name: /2 steps/ })
  }

  it('folds a prompt nobody typed and the steps into one line, and opens it', async () => {
    show(asked({ action: 'an-order-of-the-window' }))
    await openTab()

    const line = screen.getByRole('button', { name: `${en.assistant.preparedPrompt} · 2 steps` })
    expect(line).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('You are a strict editor')).toBeNull()
    expect(screen.queryByText('Read · the lyric')).toBeNull()

    fireEvent.click(line)
    expect(screen.getByText('You are a strict editor')).toBeInTheDocument()
    expect(screen.getByText('Read · the lyric')).toBeInTheDocument()
    expect(screen.getByText('Grep · the hook')).toBeInTheDocument()
  })

  it("leaves the person's own words in sight", async () => {
    show(asked({}))
    await openTab()

    expect(screen.getByText('You are a strict editor')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '2 steps' })).toBeInTheDocument()
  })

  it('stands open where Settings says so, and still folds by hand', async () => {
    localStorage.setItem('kilna.transcriptDetail', 'open')
    show(asked({ action: 'an-order-of-the-window' }))
    await openTab()

    expect(screen.getByText('Grep · the hook')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /2 steps/ }))
    expect(screen.queryByText('Grep · the hook')).toBeNull()
  })
})

describe('without the CLI', () => {
  it('still reads the chats there are, and says why nothing can be asked', async () => {
    backend.answer('assistant_status', () => ({
      available: false,
      version: null,
      reason: 'claude was not found on PATH',
    }))
    await openTab()

    expect(screen.getByText('claude was not found on PATH')).toBeInTheDocument()
    expect(
      await screen.findByText('Cut the second line; the hook lands sooner.'),
    ).toBeInTheDocument()
  })

  it('says only that, on a work with no chats to read', async () => {
    backend.answer('assistant_status', () => ({
      available: false,
      version: null,
      reason: 'claude was not found on PATH',
    }))
    backend.answer('list_chat_summaries', () => [])
    const { client } = renderApp(`/works/${IDS.song}/assistant`)
    await settled(client)

    expect(await screen.findByText(en.assistant.unavailable)).toBeInTheDocument()
    expect(screen.queryByRole('textbox', { name: en.assistant.placeholder })).toBeNull()
  })
})

describe('the dock', () => {
  it('lists every chat beside the open one, and leads to the work a chat is about', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)

    fireEvent.click(await screen.findByRole('button', { name: en.assistant.open }))
    const dock = await screen.findByRole('complementary', { name: en.assistant.title })
    await settled(client)

    // The latest chat is open beside the list, not behind a back arrow.
    const row = await within(dock).findByRole('button', { name: /Tighten the chorus/ })
    expect(row).toHaveAttribute('aria-current', 'true')
    expect(
      await within(dock).findByText('Cut the second line; the hook lands sooner.'),
    ).toBeInTheDocument()

    fireEvent.click(within(dock).getByRole('button', { name: en.assistant.chatMenu }))
    const menu = await screen.findByRole('menu')
    await act(async () =>
      fireEvent.click(within(menu).getByRole('menuitem', { name: en.assistant.openWork })),
    )
    await settled(client)

    // The card beside the chat, which stays.
    expect(await screen.findByRole('heading', { name: 'Paper Lanterns' })).toBeVisible()
    expect(dock).toBeVisible()
    expect(within(dock).getByText('Cut the second line; the hook lands sooner.')).toBeVisible()
    expect(backend.unanswered).toEqual([])
  })
})

describe('a long list of chats', () => {
  it("names an agent's chat by its work, and finds a chat by what it is about (v0.197)", async () => {
    const ws = studio()
    const asked = Array.from({ length: 12 }, (_, n) => ({
      id: `chat-${n}`,
      work_id: null,
      title: `Question number ${n}`,
      first_prompt: `Question number ${n}`,
      cost_usd: 0,
      updated_at: NOW,
    }))
    ws.chats = [
      ...ws.chats,
      ...asked,
      {
        id: 'chat-agent',
        work_id: IDS.song,
        work_title: 'Paper Lanterns',
        title: 'agent-x',
        client: 'agent-x',
        cost_usd: 0,
        updated_at: NOW,
      },
    ]
    mockBackend(answersFor(ws))
    const { client } = renderApp('/dashboard')
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: en.assistant.open }))
    const dock = await screen.findByRole('complementary', { name: en.assistant.title })
    await settled(client)

    // Named by the work, with the agent under it - not "agent-x" over it.
    const agents = await within(dock).findByRole('button', { name: /^Paper Lanterns/ })
    expect(agents).toHaveTextContent('agent-x')
    expect(within(dock).queryByRole('button', { name: /^agent-x/ })).toBeNull()

    fireEvent.change(within(dock).getByRole('textbox', { name: en.assistant.findChat }), {
      target: { value: 'number 7' },
    })
    await vi.waitFor(() =>
      expect(within(dock).queryByRole('button', { name: /Question number 3/ })).toBeNull(),
    )
    expect(within(dock).getByRole('button', { name: /Question number 7/ })).toBeInTheDocument()

    fireEvent.change(within(dock).getByRole('textbox', { name: en.assistant.findChat }), {
      target: { value: 'agent-x' },
    })
    expect(await within(dock).findByRole('button', { name: /^Paper Lanterns/ })).toBeInTheDocument()
    expect(within(dock).queryByRole('button', { name: /Question number 7/ })).toBeNull()
  })
})
