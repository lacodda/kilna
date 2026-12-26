import { describe, expect, it } from 'vitest'
import { coverFor } from '@/lib/cover'
import { coverOf } from '@/test/workspace'
import type { CoverBoard, IdeaCard, IdeaLook, ProfileConfig, SiblingCover } from '@/lib/api/types'
import {
  boardOfTask,
  cardsOf,
  counts,
  coverActionOf,
  coverTaskKey,
  gradientOf,
  ideasOnMake,
  latestProposal,
  requestOf,
  shortlist,
  shows,
  totalOf,
} from '@/lib/ideas'

const look: IdeaLook = {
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

function idea(
  id: string,
  source: IdeaCard['idea']['source'],
  verdict: IdeaCard['idea']['verdict'] = null,
  proposal: string | null = null,
): IdeaCard {
  return {
    idea: {
      id,
      profile_id: 'p',
      work_id: 'w',
      source,
      from_work_id: null,
      angle: '',
      headline: id,
      concept: {} as IdeaCard['idea']['concept'],
      verdict,
      proposal_message_id: proposal,
      created_at: '2026-10-01T00:00:00Z',
      updated_at: '2026-10-01T00:00:00Z',
    },
    look,
    from_title: null,
    picture: null,
  }
}

const sibling: SiblingCover = {
  work_id: 'clip',
  title: 'Harbour lights — clip',
  kind: 'video',
  concept: {} as SiblingCover['concept'],
  look,
  picture: null,
}

const board: CoverBoard = {
  format: '16:9',
  ideas: [
    idea('own', 'own'),
    idea('refined', 'refined', 'star'),
    idea('ai-1', 'ai', 'rejected', 'm-1'),
    idea('ai-2', 'ai', 'star', 'm-2'),
    idea('ai-3', 'ai', null, 'm-2'),
    idea('copied', 'sibling'),
  ],
  siblings: [sibling],
}

describe('the board of ideas', () => {
  it('lists the ideas newest first and the neighbours after them', () => {
    const cards = cardsOf(board)
    expect(
      cards.map((card) => (card.kind === 'idea' ? card.card.idea.id : card.sibling.work_id)),
    ).toEqual(['copied', 'ai-3', 'ai-2', 'ai-1', 'refined', 'own', 'clip'])
  })

  it('counts what each filter shows', () => {
    expect(counts(cardsOf(board))).toEqual({
      all: 7,
      latest: 2,
      star: 2,
      mine: 2,
      sibling: 2,
      rejected: 1,
    })
  })

  it('tells the last proposal’s ideas from the ones before it (v0.200)', () => {
    const cards = cardsOf(board)
    // The newest card was copied from a neighbour: the proposal is read
    // past it.
    expect(latestProposal(cards)).toBe('m-2')
    const latest = cards.filter((card) => shows(card, 'latest', 'm-2'))
    expect(latest.map((card) => card.kind === 'idea' && card.card.idea.id)).toEqual([
      'ai-3',
      'ai-2',
    ])
    expect(latestProposal(cardsOf({ ...board, ideas: [idea('own', 'own')] }))).toBeNull()
  })

  it('keeps a turned-down idea under "all" and off the shortlist', () => {
    const rejected = cardsOf(board).find(
      (card) => card.kind === 'idea' && card.card.idea.id === 'ai-1',
    )!
    expect(shows(rejected, 'all', null)).toBe(true)
    expect(shows(rejected, 'star', null)).toBe(false)
    expect(shortlist(board).map((card) => card.idea.id)).toEqual(['refined', 'ai-2'])
  })
})

describe('a task about a board', () => {
  it('is keyed the way the backend keys it, and read back', () => {
    const key = coverTaskKey('cover-ideas', 'w-1')
    expect(key).toBe('cover-ideas:cover:w-1')
    expect(boardOfTask(key)).toBe('w-1')
    expect(boardOfTask('release-meta:release:r-1')).toBeNull()
    expect(boardOfTask('critique:w-1')).toBeNull()
    expect(boardOfTask(undefined)).toBeNull()
  })

  it('asks for the person’s words only when they wrote any and want them worked out', () => {
    expect(requestOf(3, '  the sea in a room ', true)).toEqual({
      count: 3,
      refine: 'the sea in a room',
      more: false,
    })
    expect(requestOf(3, 'the sea', false).refine).toBeNull()
    expect(requestOf(0, '   ', true).refine).toBeNull()
    expect(totalOf(requestOf(2, 'x', true))).toBe(3)
    expect(totalOf(requestOf(0, '', true))).toBe(0)
  })
})

describe('the profile', () => {
  const config = {
    prompts: [
      {
        key: 'release-meta',
        template: 'Write {release}',
        scope: 'release',
        produces: 'release',
        kinds: ['audio'],
      },
      {
        key: 'cover-ideas',
        template: 'Ideas for {title}',
        scope: 'cover',
        produces: 'cover-ideas',
        kinds: ['audio', 'short'],
      },
    ],
    work_kinds: [
      { key: 'song', label: 'Song' },
      { key: 'audio', label: 'Audio', cover: true },
      { key: 'short', label: 'Short' },
    ],
  } as unknown as ProfileConfig

  it('finds the action that proposes ideas for a kind', () => {
    expect(coverActionOf(config, 'audio')?.key).toBe('cover-ideas')
    expect(coverActionOf(config, 'song')).toBeUndefined()
    // Named, but its covers are switched off (v1.40).
    expect(coverActionOf(config, 'short')).toBeUndefined()
  })

  it('asks for three ideas on "Make…" unless it says otherwise, and never more than five', () => {
    expect(ideasOnMake(config)).toBe(3)
    expect(ideasOnMake({ ...config, cover_ideas: 0 })).toBe(0)
    expect(ideasOnMake({ ...config, cover_ideas: 9 })).toBe(5)
  })
})

describe('the colours of an idea with no picture yet (v1.0)', () => {
  const ground = { id: 'g', name: 'Ink', label: null, colour: '#101020', picture: null }
  const pink = { name: 'pink', color: '#ff48b0', stops: [] }

  it('falls from its ground into its accent', () => {
    expect(gradientOf(coverOf({ accent: pink }), { ...look, background: ground }, 'one')).toBe(
      'linear-gradient(135deg, #101020, #ff48b0)',
    )
  })

  it('says every stop of a gradient accent, and one colour alone as itself', () => {
    const accent = { ...pink, stops: ['#ff48b0', '#ffd200'] }
    expect(gradientOf(coverOf({ accent }), look, 'one')).toBe(
      'linear-gradient(135deg, #ff48b0, #ffd200)',
    )
    expect(gradientOf(coverOf({ accent: pink }), look, 'one')).toBe(
      'linear-gradient(135deg, #ff48b0, #ff48b0)',
    )
  })

  it('has the colours of its id when it names none', () => {
    expect(gradientOf(coverOf({}), look, 'one')).toBe(coverFor('one'))
  })
})
