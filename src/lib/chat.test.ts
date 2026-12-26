import { afterEach, describe, expect, it } from 'vitest'
import i18n from '@/i18n'
import type { JsonValue } from '@/lib/api/generated/serde_json/JsonValue'
import type { Message, Run } from '@/lib/api/types'
import { chatLabel, conversation, offers, pending, shownChat, taskLabel } from '@/lib/chat'
import { studio } from '@/test/workspace'
import union from '@/lib/api/generated/Proposal.ts?raw'
import reader from '@/lib/chat.ts?raw'

let counter = 0
const message = (
  role: 'user' | 'assistant',
  body: string,
  at: string,
  meta: Record<string, JsonValue> = {},
): Message => ({
  id: `m${String(++counter)}`,
  chat_id: 'c1',
  role,
  body,
  meta,
  created_at: at,
})

const run = (id: string, prompt: string, at: string, partial: Partial<Run> = {}): Run => ({
  id,
  chat_id: 'c1',
  prompt,
  state: 'done',
  events: [],
  started_at: at,
  ...partial,
})

describe('conversation', () => {
  it('pairs both sides of a tagged exchange with their run', () => {
    const items = conversation(
      [
        message('user', 'shorten the verse', 't1', { run_id: 'r1' }),
        message('assistant', 'done, here it is', 't2', { run_id: 'r1' }),
      ],
      [
        run('r1', 'shorten the verse', 't1', {
          events: [
            { kind: 'tool', name: 'Read', detail: 'x' },
            { kind: 'finished', body: 'done, here it is', cost_usd: 0.12 },
          ],
        }),
      ],
    )

    expect(items).toHaveLength(1)
    expect(items[0]?.prompt).toBe('shorten the verse')
    expect(items[0]?.run?.steps).toEqual(['Read · x'])
    expect(items[0]?.answer?.body).toBe('done, here it is')
    // The price is the run's, read off the event that ended it (v0.107).
    expect(items[0]?.run?.cost).toBe(0.12)
  })

  it('pairs the untagged past by text, oldest first, one to one', () => {
    // The same question asked twice, stored before messages carried run ids:
    // each message must claim its own run, in order, with no duplicates.
    const items = conversation(
      [
        message('user', 'again', 't1'),
        message('assistant', 'first answer', 't2'),
        message('user', 'again', 't3'),
        message('assistant', 'second answer', 't4'),
      ],
      [run('r1', 'again', 't1'), run('r2', 'again', 't3')],
    )

    expect(items).toHaveLength(2)
    expect(items[0]?.answer?.body).toBe('first answer')
    expect(items[1]?.answer?.body).toBe('second answer')
    expect(items[0]?.run).not.toBeNull()
    expect(items[1]?.run).not.toBeNull()
  })

  it('keeps a plain transcript readable with no runs at all', () => {
    const items = conversation(
      [message('user', 'hello', 't1'), message('assistant', 'hi', 't2')],
      [],
    )

    expect(items).toHaveLength(1)
    expect(items[0]?.run).toBeNull()
    expect(items[0]?.answer?.body).toBe('hi')
  })

  it('lets an answer without a recorded question stand alone', () => {
    const items = conversation([message('assistant', 'orphan', 't1')], [])

    expect(items).toHaveLength(1)
    expect(items[0]?.prompt).toBeNull()
    expect(items[0]?.answer?.body).toBe('orphan')
  })

  it('shows a run whose question never reached the transcript', () => {
    const items = conversation([], [run('r1', 'lost question', 't1')])

    expect(items).toHaveLength(1)
    expect(items[0]?.prompt).toBe('lost question')
    expect(items[0]?.run).not.toBeNull()
  })

  it('keeps a stopped run under its own question, not the next one', () => {
    const items = conversation(
      [
        message('user', 'first', 't1', { run_id: 'r1' }),
        message('user', 'second', 't2', { run_id: 'r2' }),
      ],
      [
        run('r1', 'first', 't1', { state: 'cancelled', events: [{ kind: 'stopped' }] }),
        run('r2', 'second', 't2', { state: 'running' }),
      ],
    )

    expect(items[0]?.run?.cancelled).toBe(true)
    expect(items[1]?.run?.working).toBe(true)
  })

  it('an answer naming its run lands on its own question, not the newest waiting one', () => {
    // Two runs going at once, and the one asked first finishes first: its
    // answer must reach the first question even though the second is also
    // still waiting — which is exactly what guessing by order gets wrong.
    const items = conversation(
      [
        message('user', 'asked first', 't1', { run_id: 'r1' }),
        message('user', 'asked second', 't2', { run_id: 'r2' }),
        message('assistant', 'answer to the first', 't3', { run_id: 'r1' }),
      ],
      [run('r1', 'asked first', 't1'), run('r2', 'asked second', 't2', { state: 'running' })],
    )

    expect(items[0]?.answer?.body).toBe('answer to the first')
    expect(items[1]?.answer).toBeNull()
  })

  it('orders exchanges by time even when a run had to stand alone', () => {
    const items = conversation(
      [message('user', 'late', 't5', { run_id: 'r2' })],
      [run('r1', 'early and lost', 't1'), run('r2', 'late', 't5')],
    )

    expect(items.map((item) => item.prompt)).toEqual(['early and lost', 'late'])
  })
})

describe('a proposal on an answer', () => {
  it('is carried onto the exchange', () => {
    const items = conversation(
      [
        message('user', 'score it', 't1', { run_id: 'r1' }),
        message('assistant', 'Here you go.', 't2', {
          run_id: 'r1',
          proposal: { kind: 'score', axes: { hook: 8 }, note: 'the chorus lands' },
        }),
      ],
      [],
    )

    const proposal = items[0]?.answer?.proposal
    expect(proposal?.kind).toBe('score')
    if (proposal?.kind !== 'score') throw new Error('not a score')
    expect(proposal.axes).toEqual({ hook: 8 })
    expect(proposal.note).toBe('the chorus lands')
  })

  it('reads a version proposed from outside the window, with who and why', () => {
    const items = conversation(
      [
        message('assistant', 'the whole new text', 't1', {
          source: 'mcp',
          client: 'Claude Code',
          note: 'tightened the chorus',
          proposal: { kind: 'version', role: 'lyrics', label: 'tighter' },
        }),
      ],
      [],
    )

    const answer = items[0]?.answer
    expect(answer?.source).toBe('Claude Code')
    expect(answer?.note).toBe('tightened the chorus')
    expect(answer?.proposal).toEqual({ kind: 'version', role: 'lyrics', label: 'tighter' })
  })

  it('reads a proposed note, and nothing from a kind it does not know', () => {
    const items = conversation(
      [
        message('assistant', 'try a key change', 't1', {
          proposal: { kind: 'note', title: 'Bridge' },
        }),
        message('assistant', 'whatever', 't2', { proposal: { kind: 'tier', tier: 'gold' } }),
        message('assistant', 'no role', 't3', { proposal: { kind: 'version' } }),
      ],
      [],
    )

    expect(items[0]?.answer?.proposal).toEqual({ kind: 'note', title: 'Bridge' })
    expect(items[1]?.answer?.proposal).toBeNull()
    expect(items[2]?.answer?.proposal).toBeNull()
    expect(items[0]?.answer?.source).toBeNull()
  })

  it('reads what answers about a comment or a style propose, and only whole', () => {
    // Until v0.77 these three kinds read as nothing, so a drafted reply said
    // nothing under its answer and a style's description had no button.
    const items = conversation(
      [
        message('assistant', 'Thank you!', 't1', {
          proposal: { kind: 'reply', comment_id: 'c-1' },
        }),
        message('assistant', 'read', 't2', {
          proposal: { kind: 'comment', channel: 'main', body: 'loved it' },
        }),
        message('assistant', 'Low sun, teal and amber.', 't3', {
          proposal: { kind: 'description', style_id: 'b-7' },
        }),
        message('assistant', 'broken', 't4', { proposal: { kind: 'description' } }),
        message('assistant', 'broken', 't5', { proposal: { kind: 'reply' } }),
      ],
      [],
    )

    expect(items.map((item) => item.answer?.proposal?.kind ?? null)).toEqual([
      'reply',
      'comment',
      'description',
      null,
      null,
    ])
  })

  it('reads a short style, a variant for a short, a card note and bricks, and only whole', () => {
    // All four fell to the default until v0.168.1: the proposal stood in the
    // chat as words, with nothing to take it by.
    const items = conversation(
      [
        message('assistant', 'a style', 't1', {
          proposal: { kind: 'short', style: { variants: [] } },
        }),
        message('assistant', 'a variant', 't2', {
          proposal: { kind: 'short', work_id: 'w-1', variant: 'night' },
        }),
        message('assistant', 'a note', 't3', { proposal: { kind: 'cardNote', note_id: 'n-1' } }),
        message('assistant', 'bricks', 't4', {
          proposal: { kind: 'bricks', package: { bricks: [] } },
        }),
        message('assistant', 'broken', 't5', { proposal: { kind: 'short' } }),
        message('assistant', 'broken', 't6', { proposal: { kind: 'bricks' } }),
      ],
      [],
    )

    expect(items.map((item) => item.answer?.proposal?.kind ?? null)).toEqual([
      'short',
      'short',
      'cardNote',
      'bricks',
      null,
      null,
    ])
    expect(offers(items[0]!, true)).toEqual({ insert: false, keep: false })
  })

  it('reads every kind of proposal the backend can send', () => {
    // A kind added to the backend's union and not here is a card nobody sees:
    // the answer stands as plain words and nothing says a word about it.
    const sent = [...union.matchAll(/"kind": "([A-Za-z]+)"/g)].map((found) => found[1])
    expect(sent.length).toBeGreaterThan(20)
    const unread = sent.filter((kind) => !reader.includes(`case '${String(kind)}':`))
    expect(unread).toEqual([])
  })

  it('reads what answers about a release or the canon propose, and only whole', () => {
    // The canon's two read as nothing from v0.84 until v0.86: a package of
    // cards had no button under its answer.
    const items = conversation(
      [
        message('assistant', 'fields', 't1', {
          proposal: { kind: 'release', release_id: 'r-1', fields: { title: 'Harbour lights' } },
        }),
        message('assistant', 'cards', 't2', {
          proposal: { kind: 'canon', package: { cards: [] } },
        }),
        message('assistant', 'A lantern on wet stone.', 't3', {
          proposal: { kind: 'cardPrompt', note_id: 'n-1' },
        }),
        message('assistant', 'broken', 't4', { proposal: { kind: 'canon' } }),
        message('assistant', 'broken', 't5', { proposal: { kind: 'cardPrompt' } }),
        message('assistant', 'broken', 't6', { proposal: { kind: 'release' } }),
      ],
      [],
    )

    expect(items.map((item) => item.answer?.proposal?.kind ?? null)).toEqual([
      'release',
      'canon',
      'cardPrompt',
      null,
      null,
      null,
    ])
  })

  it('reads words proposed for the record, and only with their list', () => {
    // An action that produces words, and `propose_words` (v0.90, ADR 0052).
    const items = conversation(
      [
        message('assistant', 'words', 't1', {
          proposal: { kind: 'words', package: { words: [{ word: 'пульсар', bank: true }] } },
        }),
        message('assistant', 'broken', 't2', { proposal: { kind: 'words', package: {} } }),
        message('assistant', 'broken', 't3', { proposal: { kind: 'words', package: null } }),
      ],
      [],
    )

    expect(items.map((item) => item.answer?.proposal?.kind ?? null)).toEqual(['words', null, null])
  })

  it('is absent on an ordinary answer', () => {
    const items = conversation(
      [message('user', 'ask', 't1'), message('assistant', 'prose', 't2')],
      [],
    )

    expect(items[0]?.answer?.proposal).toBeNull()
  })

  it('ignores a shape this build does not understand', () => {
    // A newer backend could attach something else entirely; an unreadable
    // proposal must not put a broken apply button on the answer.
    const items = conversation(
      [
        message('user', 'ask', 't1'),
        message('assistant', 'answer', 't2', { proposal: { kind: 'telepathy' } }),
      ],
      [],
    )

    expect(items[0]?.answer?.proposal).toBeNull()
  })
})

describe('chatLabel', () => {
  it('prefers the given name, then the first question, then the fallback', () => {
    const base = { id: 'c', work_id: null, cost_usd: 0, updated_at: 't' }

    expect(chatLabel({ ...base, title: 'Named', first_prompt: 'asked' }, 'New chat')).toBe('Named')
    expect(chatLabel({ ...base, first_prompt: 'asked' }, 'New chat')).toBe('asked')
    expect(chatLabel(base, 'New chat')).toBe('New chat')
  })

  describe('of a task', () => {
    const base = { id: 'c', work_id: null, cost_usd: 0, updated_at: 't' }
    const config = studio().profile.config

    afterEach(async () => {
      await i18n.changeLanguage('en')
    })

    it("says the action's word in the window's language, and the rest as written", async () => {
      // Named when it was made, in English - the name is kept as it is.
      const reply = { ...base, title: 'Draft a reply · Mara', action: 'reply-to-comment' }
      expect(chatLabel(reply, 'New chat', config)).toBe('Draft a reply · Mara')

      await i18n.changeLanguage('ru')
      const said = chatLabel(reply, 'New chat', config)
      expect(said.endsWith(' · Mara')).toBe(true)
      expect(said.startsWith('Draft a reply')).toBe(false)

      // A chat older than the key it carries is read by the word itself.
      expect(chatLabel({ ...base, title: 'Draft a reply · Mara' }, 'New chat', config)).toBe(said)
      // Without the profile there is nothing to read it by.
      expect(chatLabel(reply, 'New chat')).toBe('Draft a reply · Mara')
    })

    it('says a task that has just started the way its chat is listed', async () => {
      const title = 'Draft a reply · Mara'
      expect(taskLabel(title, config)).toBe(title)

      await i18n.changeLanguage('ru')
      expect(taskLabel(title, config)).toBe(chatLabel({ ...base, title }, 'New chat', config))
      expect(taskLabel(title, config)).not.toBe(title)
      expect(taskLabel(title)).toBe(title)
    })

    it('says the door a release task is about, at the end of its name', async () => {
      await i18n.changeLanguage('ru')
      const meta = { ...base, title: 'Release meta · Harbour · Streaming', action: 'release-meta' }

      const parts = chatLabel(meta, 'New chat', config).split(' · ')

      expect(parts).toHaveLength(3)
      expect(parts[0]).not.toBe('Release meta')
      expect(parts[1]).toBe('Harbour')
      expect(parts[2]).not.toBe('Streaming')
    })

    it('leaves a name alone that only looks like one', async () => {
      await i18n.changeLanguage('ru')
      // Typed by a person: no action's word at its head.
      expect(chatLabel({ ...base, title: 'Ideas · Draft a reply' }, 'New chat', config)).toBe(
        'Ideas · Draft a reply',
      )
      // A work titled like a door, in the middle of the name, is a title.
      const named = chatLabel(
        { ...base, title: 'Cover ideas · Streaming', action: 'cover-ideas' },
        'New chat',
        config,
      )
      expect(named.endsWith(' · Streaming')).toBe(true)
    })
  })
})

describe('pending', () => {
  it('counts proposals nobody applied and skips the applied, the prose and the growing', () => {
    const items = conversation(
      [
        message('assistant', 'a', '2026-01-01T00:00:00Z', {
          proposal: { kind: 'version', role: 'lyrics' },
        }),
        message('assistant', 'b', '2026-01-01T00:00:01Z', {
          proposal: { kind: 'note' },
          applied: { message_id: 'x', at: '2026-01-01T00:00:02Z', notes: ['n1'] },
        }),
        message('assistant', 'c', '2026-01-01T00:00:03Z', {
          proposal: { kind: 'work', title: 'Winter road', work_kind: 'song' },
        }),
        message('assistant', 'just prose', '2026-01-01T00:00:04Z'),
      ],
      [],
    )

    const waiting = pending(items)

    expect(waiting.map((item) => item.answer?.body)).toEqual(['a', 'c'])
    expect(items[1]?.answer?.applied?.notes).toEqual(['n1'])
    expect(items[2]?.answer?.proposal?.kind).toBe('work')
  })

  it('does not read a mark without a moment as applied', () => {
    const items = conversation(
      [
        message('assistant', 'a', '2026-01-01T00:00:00Z', {
          proposal: { kind: 'note' },
          applied: 'yes',
        }),
      ],
      [],
    )
    expect(items[0]?.answer?.applied).toBeNull()
    expect(pending(items)).toHaveLength(1)
  })

  it('skips a proposal somebody turned down', () => {
    // The backend's *apply all* leaves a refused proposal alone; the count
    // over the button has to say the same, or it promises one too many.
    const items = conversation(
      [
        message('assistant', 'refused', '2026-01-01T00:00:00Z', {
          proposal: { kind: 'note' },
          dismissed: '2026-01-01T00:00:05Z',
        }),
        message('assistant', 'wanted', '2026-01-01T00:00:01Z', { proposal: { kind: 'note' } }),
      ],
      [],
    )

    expect(items[0]?.answer?.dismissed).toBe('2026-01-01T00:00:05Z')
    expect(items[1]?.answer?.dismissed).toBeNull()
    expect(pending(items).map((item) => item.answer?.body)).toEqual(['wanted'])
  })
})

describe('offers', () => {
  const answered = (meta: Record<string, unknown> = {}, partial: Partial<Run> = {}) =>
    conversation(
      [
        message('user', 'ask', '2026-01-01T00:00:00Z', { run_id: 'r9' }),
        message('assistant', 'answer', '2026-01-01T00:00:01Z', { run_id: 'r9', ...meta }),
      ],
      [run('r9', 'ask', '2026-01-01T00:00:00Z', partial)],
    )[0]!

  it('offers inserting and keeping a plain answer, inserting only on a work', () => {
    expect(offers(answered(), true)).toEqual({ insert: true, keep: true })
    expect(offers(answered(), false)).toEqual({ insert: false, keep: true })
  })

  it('offers nothing while the answer is still growing', () => {
    expect(offers(answered({}, { state: 'running' }), true)).toEqual({
      insert: false,
      keep: false,
    })
  })

  it('leaves a proposal with a card of its own to that card', () => {
    const own = [
      { kind: 'version', role: 'lyrics' },
      { kind: 'work', title: 'Winter road' },
      { kind: 'scenes', scenes: [] },
      { kind: 'reply', comment_id: 'c1' },
      { kind: 'comment', channel: 'main', body: 'nice' },
      { kind: 'description', style_id: 's1' },
    ]
    for (const proposal of own) {
      expect(offers(answered({ proposal }), true), proposal.kind).toEqual({
        insert: false,
        keep: false,
      })
    }
  })

  it('does not keep a proposed note twice, and still lets a score be inserted', () => {
    expect(offers(answered({ proposal: { kind: 'note' } }), true)).toEqual({
      insert: true,
      keep: false,
    })
    expect(offers(answered({ proposal: { kind: 'score', axes: { hook: 8 } } }), true)).toEqual({
      insert: true,
      keep: true,
    })
  })
})

describe('shownChat', () => {
  const list = [{ id: 'newest' }, { id: 'older' }]

  it('shows the chosen chat while the list has it', () => {
    expect(shownChat(list, 'older', null)).toBe('older')
  })

  it('falls back to the latest when the chosen one is gone, and to none on no chats', () => {
    expect(shownChat(list, 'deleted', null)).toBe('newest')
    expect(shownChat(list, null, null)).toBe('newest')
    expect(shownChat([], null, null)).toBeNull()
  })

  it('keeps a chat just made before the list has caught up with it', () => {
    // The first question makes the chat and the list is refetched after:
    // until it lands, falling back would drop the question into a blank chat.
    expect(shownChat([], 'fresh', 'fresh')).toBe('fresh')
    expect(shownChat(list, 'fresh', 'fresh')).toBe('fresh')
  })
})
