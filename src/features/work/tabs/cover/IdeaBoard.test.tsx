import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { CoverBoard, IdeaCard, IdeaLook, SiblingCover, WorkPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, coverOf, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The board of ideas on the Cover tab (v0.89): what the window asks the
 * backend for when a person writes an idea, asks for more, judges a card or
 * takes one into the constructor. What lands on the board is the backend's;
 * these hold the window to what it sends.
 */

let backend: Backend
let workspace: Studio

const LOOK: IdeaLook = {
  scheme: null,
  layout: null,
  style: null,
  background: null,
  mark: null,
  heroes: [],
  layers: [],
  subject: null,
  disc: false,
  ground: null,
}

function idea(id: string, over: Partial<IdeaCard['idea']> = {}): IdeaCard {
  return {
    idea: {
      id,
      profile_id: IDS.profile,
      work_id: IDS.video,
      source: 'ai',
      from_work_id: null,
      angle: 'from below',
      headline: `Idea ${id}`,
      concept: coverOf({ idea: `What ${id} says`, scene: `what ${id} shows` }),
      verdict: null,
      proposal_message_id: null,
      created_at: '2026-09-20T10:00:00Z',
      updated_at: '2026-09-20T10:00:00Z',
      ...over,
    },
    look: LOOK,
    from_title: null,
    picture: null,
  }
}

const SIBLING: SiblingCover = {
  work_id: IDS.audio,
  title: 'Paper Lanterns — audio',
  kind: 'audio',
  concept: coverOf({ idea: 'A lantern on the water', scene: 'a lantern on dark water' }),
  look: LOOK,
  picture: null,
}

function board(over: Partial<CoverBoard> = {}): CoverBoard {
  return { format: '16:9', ideas: [], siblings: [], ...over }
}

beforeEach(() => {
  localStorage.clear()
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    update_work: ({ id, patch }) => {
      const work = workspace.works.find((one) => one.id === id)!
      Object.assign(work, patch as WorkPatch)
      return work
    },
    add_own_idea: ({ workId, words }) =>
      idea('own', {
        source: 'own',
        work_id: workId as string,
        concept: coverOf({ idea: words as string }),
      }).idea,
    start_cover_task: ({ id, action }) => ({
      chatId: 'chat-ideas',
      runId: 'run-ideas',
      taskKey: `${action as string}:cover:${id as string}`,
      title: 'Cover ideas',
    }),
    judge_idea: ({ id, verdict }) => ({ ...idea(id as string).idea, verdict }),
    reword_idea: ({ id }) => idea(id as string).idea,
    judge_sibling_cover: ({ siblingId }) =>
      idea('copied', { source: 'sibling', from_work_id: siblingId as string }).idea,
    take_idea: () => workspace.works.find((one) => one.id === IDS.video)!,
    take_sibling_cover: () => workspace.works.find((one) => one.id === IDS.video)!,
    stop_task: () => true,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function openBoard() {
  const { client } = renderApp(`/works/${IDS.video}/cover`)
  await screen.findByRole('region', { name: en.ideas.composer })
  await settled(client)
}

describe('the board of ideas', () => {
  it('opens on a cover with nothing in it, and asking puts the person’s idea on it first', async () => {
    await openBoard()

    const words = screen.getByRole('textbox', { name: en.ideas.own })
    fireEvent.change(words, { target: { value: 'The lantern keeper asleep by the river' } })
    fireEvent.click(screen.getByRole('button', { name: en.ideas.generate }))

    await waitFor(() => expect(backend.argsOf('start_cover_task')).toHaveLength(1))
    expect(backend.argsOf('add_own_idea')).toEqual([
      { workId: IDS.video, words: 'The lantern keeper asleep by the river' },
    ])
    expect(backend.argsOf('start_cover_task')[0]).toEqual({
      id: IDS.video,
      action: 'cover-ideas',
      request: { count: 3, refine: 'The lantern keeper asleep by the river', more: false },
    })
  })

  it('shows the last proposal’s ideas apart from the ones already there (v0.200)', async () => {
    backend.answer('cover_board', () =>
      board({
        ideas: [
          idea('old', { proposal_message_id: 'm-1' }),
          idea('mine', { source: 'own' }),
          idea('new-a', { proposal_message_id: 'm-2', verdict: 'star' }),
          idea('new-b', { proposal_message_id: 'm-2' }),
        ],
      }),
    )
    await openBoard()
    fireEvent.click(
      within(screen.getByRole('group', { name: en.ideas.filter })).getByRole('button', {
        name: new RegExp(`^${en.ideas.filters.latest}\\s*2`),
      }),
    )
    const shown = screen.getAllByRole('article').map((card) => card.getAttribute('aria-label'))
    expect(shown).toEqual(['Idea new-b', 'Idea new-a'])
  })

  it('offers no last proposal on a board no proposal has reached', async () => {
    backend.answer('cover_board', () => board({ ideas: [idea('mine', { source: 'own' })] }))
    await openBoard()
    expect(
      within(screen.getByRole('group', { name: en.ideas.filter })).getByRole('button', {
        name: new RegExp(`^${en.ideas.filters.all}`),
      }),
    ).toBeVisible()
    expect(
      within(screen.getByRole('group', { name: en.ideas.filter })).queryByRole('button', {
        name: new RegExp(`^${en.ideas.filters.latest}`),
      }),
    ).toBeNull()
  })

  it('stars a card, turns another down, and takes one into the constructor', async () => {
    backend.answer('cover_board', () => board({ ideas: [idea('one'), idea('two')] }))
    await openBoard()

    const one = screen.getByRole('article', { name: 'Idea one' })
    fireEvent.click(within(one).getByRole('button', { name: en.ideas.star }))
    await waitFor(() =>
      expect(backend.argsOf('judge_idea')).toEqual([{ id: 'one', verdict: 'star' }]),
    )

    const two = screen.getByRole('article', { name: 'Idea two' })
    fireEvent.click(within(two).getByRole('button', { name: en.ideas.reject }))
    await waitFor(() => expect(backend.argsOf('judge_idea')).toHaveLength(2))
    expect(backend.argsOf('judge_idea')[1]).toEqual({ id: 'two', verdict: 'rejected' })

    fireEvent.click(within(one).getByRole('button', { name: en.ideas.take }))
    await waitFor(() => expect(backend.argsOf('take_idea')).toEqual([{ id: 'one' }]))
    // Taken in, the idea is shown where the cover is built from it.
    expect(await screen.findByRole('region', { name: en.cover.idea.title })).toBeInTheDocument()
  })

  // v0.242: the words of an idea are edited where it lies.
  it('rewords an idea on the board, and offers no words of a neighbour’s cover', async () => {
    backend.answer('cover_board', () => board({ ideas: [idea('one')], siblings: [SIBLING] }))
    await openBoard()

    const offered = screen.getByRole('article', { name: SIBLING.title })
    expect(within(offered).queryByRole('button', { name: en.ideas.reword })).toBeNull()

    const one = screen.getByRole('article', { name: 'Idea one' })
    fireEvent.click(within(one).getByRole('button', { name: en.ideas.reword }))
    const dialog = await screen.findByRole('dialog', { name: en.ideas.rewordTitle })
    fireEvent.change(within(dialog).getByRole('textbox', { name: en.ideas.words.headline }), {
      target: { value: 'The last lantern' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: en.ideas.rewordSave }))
    await waitFor(() =>
      expect(backend.argsOf('reword_idea')).toEqual([
        {
          id: 'one',
          words: { headline: 'The last lantern', angle: 'from below', idea: 'What one says' },
        },
      ]),
    )
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('says what an idea is built from down to its layers, its disc and its ground', async () => {
    const named = (name: string) => ({ id: name, name, label: null, colour: null, picture: null })
    backend.answer('cover_board', () =>
      board({
        ideas: [
          {
            ...idea('one'),
            look: {
              ...LOOK,
              background: named('Slate'),
              ground: 'flat',
              subject: 'none',
              disc: true,
              layers: [{ place: 'lighting', brick: named('Low sun') }],
            },
          },
        ],
      }),
    )
    await openBoard()
    const one = screen.getByRole('article', { name: 'Idea one' })
    expect(within(one).getByText(`Slate · ${en.ideas.flatGround}`)).toBeVisible()
    expect(within(one).getByText(`${en.cover.subject.none} · ${en.ideas.disc}`)).toBeVisible()
    expect(within(one).getByText(/: Low sun$/)).toBeVisible()
  })

  it('names an idea’s heroes under its headline, and only once when they are its title', async () => {
    backend.answer('cover_board', () =>
      board({
        ideas: [
          { ...idea('one'), look: { ...LOOK, heroes: ['Wren', 'Barney'], disc: true } },
          {
            ...idea('two', { headline: '' }),
            look: { ...LOOK, heroes: ['Wren', 'Barney'] },
          },
        ],
      }),
    )
    await openBoard()
    const one = screen.getByRole('article', { name: 'Idea one' })
    expect(within(one).getByText(`Wren, Barney · ${en.ideas.disc}`)).toBeVisible()
    const two = screen.getByRole('article', { name: 'Wren, Barney' })
    expect(within(two).getAllByText('Wren, Barney')).toHaveLength(1)
  })

  // The badge used to live as long as the window did.
  it('marks what arrived since the board was last looked at, until it is judged', async () => {
    const later = { created_at: '2026-09-21T10:00:00Z' }
    localStorage.setItem(
      'kilna.cover.boards',
      JSON.stringify({ [IDS.video]: { upto: '2026-09-20T10:00:00Z', fresh: [] } }),
    )
    backend.answer('cover_board', () =>
      board({
        ideas: [
          idea('old'),
          idea('new', later),
          idea('starred', { ...later, verdict: 'star' }),
          idea('mine', { ...later, source: 'own' }),
        ],
      }),
    )
    await openBoard()
    const badge = (name: string) =>
      within(screen.getByRole('article', { name })).queryByText(en.ideas.fresh)
    expect(badge('Idea new')).toBeVisible()
    expect(badge('Idea old')).toBeNull()
    expect(badge('Idea starred')).toBeNull()
    expect(badge('Idea mine')).toBeNull()
  })

  it('reads an agent’s note above the board, beside the ideas it waits with', async () => {
    backend.answer('pending_proposals', () => [
      {
        message_id: 'm-1',
        chat_id: 'c-1',
        chat_title: 'Claude',
        work_id: IDS.video,
        kind: 'coverIdeas',
        board: null,
        note: 'Two of them stand on the bridge verse.',
        created_at: NOW,
      },
    ])
    await openBoard()
    expect(await screen.findByText('Two of them stand on the bridge verse.')).toBeVisible()
  })

  it('offers a neighbour’s cover, and a star copies it onto the board', async () => {
    backend.answer('cover_board', () => board({ siblings: [SIBLING] }))
    await openBoard()

    const offered = screen.getByRole('article', { name: SIBLING.title })
    fireEvent.click(within(offered).getByRole('button', { name: en.ideas.star }))

    await waitFor(() =>
      expect(backend.argsOf('judge_sibling_cover')).toEqual([
        { workId: IDS.video, siblingId: IDS.audio, verdict: 'star' },
      ]),
    )
  })

  it('stands skeletons while ideas are written, and Stop stops the run whoever started it', async () => {
    const key = `cover-ideas:cover:${IDS.video}`
    backend.answer('active_tasks', () => [key])
    await openBoard()

    // As many as were last asked for on this board, or as "Make…" asks for.
    const line = await screen.findByText(/Writing \d ideas/)
    const status = line.closest<HTMLElement>('[role="status"]')!
    fireEvent.click(within(status).getByRole('button', { name: en.ideas.stop }))

    await waitFor(() => expect(backend.argsOf('stop_task')).toEqual([{ key }]))
  })

  it('asks for more in the direction of the shortlist only once something is starred', async () => {
    backend.answer('cover_board', () => board({ ideas: [idea('one')] }))
    await openBoard()
    const more = screen.getByRole('button', { name: /More in this direction/ })
    expect(more).toHaveAttribute('aria-disabled', 'true')

    backend.answer('cover_board', () => board({ ideas: [idea('one', { verdict: 'star' })] }))
    fireEvent.click(
      within(screen.getByRole('article', { name: 'Idea one' })).getByRole('button', {
        name: en.ideas.star,
      }),
    )
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /More in this direction/ })).not.toHaveAttribute(
        'aria-disabled',
        'true',
      ),
    )
    fireEvent.click(screen.getByRole('button', { name: /More in this direction/ }))
    await waitFor(() => expect(backend.argsOf('start_cover_task')).toHaveLength(1))
    expect(backend.argsOf('start_cover_task')[0]?.request).toEqual({
      count: 3,
      refine: null,
      more: true,
    })
  })
})
