import { describe, expect, it } from 'vitest'
import type { Trial, TrialBoard, TrialCard } from '@/lib/api/types'
import {
  arranged,
  aroundOfLabTask,
  boardOfLabTask,
  counts,
  fix,
  harvestKindsOf,
  labActionOf,
  labKindsFor,
  labTaskKey,
  orderAfter,
  seriesOf,
  sweep,
} from '@/lib/trials'
import { studio } from '@/test/workspace'

function card(id: string, over: Partial<Trial> = {}): TrialCard {
  return {
    trial: {
      id,
      profile_id: 'p',
      work_id: 'lab',
      series: 'sweep',
      position: 1,
      parent_id: null,
      angle: '',
      body: id,
      bricks: [],
      reference: '',
      outcome: '',
      verdict: null,
      source_version_id: null,
      run_first: false,
      created_at: '2026-10-01T10:00:00Z',
      updated_at: '2026-10-01T10:00:00Z',
      ...over,
    },
    takes: [],
    offered: [],
    harvest: [],
    lost_anchors: [],
    source: null,
  }
}

function board(cards: TrialCard[], series: string[]): TrialBoard {
  return {
    work_id: 'lab',
    anchors: [],
    harvest_role: 'style',
    harvest_kinds: ['song'],
    composition: 'sound',
    judged: 'heard',
    series,
    trials: cards,
  }
}

describe('the board as a tree', () => {
  const cards = [
    card('core', { verdict: 'drop' }),
    card('slower', { parent_id: 'core', verdict: 'keep' }),
    card('denser', { parent_id: 'core' }),
    card('elsewhere', { parent_id: 'core', series: 'around' }),
  ]

  it('nests a variation under the trial it varies, in its series', () => {
    const groups = seriesOf(board(cards, ['sweep', 'around']))
    expect(groups.map((group) => group.series)).toEqual(['sweep', 'around'])
    expect(groups[0]!.rows.map((row) => [row.card.trial.id, row.depth])).toEqual([
      ['core', 0],
      ['slower', 1],
      ['denser', 1],
    ])
    expect(groups[1]!.rows.map((row) => [row.card.trial.id, row.depth])).toEqual([['elsewhere', 0]])
  })

  it('raises the children of a trial a filter hides', () => {
    const groups = seriesOf(board(cards, ['sweep', 'around']), 'keep')
    expect(groups).toHaveLength(1)
    expect(groups[0]!.rows.map((row) => [row.card.trial.id, row.depth])).toEqual([['slower', 0]])
  })

  it('counts each filter', () => {
    expect(counts(cards)).toEqual({ all: 4, keep: 1, open: 2, drop: 1 })
  })
})

describe('a trial moved in its series', () => {
  /** A core with two variations, and two trials beside it. */
  const cards = [
    card('core'),
    card('slower', { parent_id: 'core' }),
    card('denser', { parent_id: 'core' }),
    card('second', { verdict: 'drop' }),
    card('third'),
    card('elsewhere', { series: 'around' }),
  ]
  const whole = board(cards, ['sweep', 'around'])
  const move = (id: string, to: number, filter: 'all' | 'open' = 'all') =>
    orderAfter(whole, seriesOf(whole, filter)[0]!, id, to)

  it('passes one sibling a step, whatever hangs under it', () => {
    // Down from the top: past "second", not in among its own variations.
    expect(move('core', 1)).toEqual(['second', 'slower', 'denser', 'core', 'third'])
    expect(move('third', 3)).toEqual(['core', 'slower', 'denser', 'third', 'second'])
    expect(move('denser', 1)).toEqual(['core', 'denser', 'slower', 'second', 'third'])
  })

  it('passes the siblings that stand above the place it is dropped at', () => {
    expect(move('third', 0)).toEqual(['third', 'slower', 'denser', 'core', 'second'])
    expect(move('core', 4)).toEqual(['second', 'slower', 'denser', 'third', 'core'])
  })

  it('draws the order it gives as the person asked for it', () => {
    const after = arranged(whole, move('third', 0)!)
    expect(after.trials.at(-1)!.trial.id).toBe('elsewhere')
    expect(seriesOf(after)[0]!.rows.map((row) => row.card.trial.id)).toEqual([
      'third',
      'core',
      'slower',
      'denser',
      'second',
    ])
  })

  it('leaves a trial a filter hides where it stood', () => {
    // "second" is dropped, and not shown among the ones not judged yet.
    expect(move('third', 0, 'open')).toEqual(['third', 'slower', 'denser', 'core', 'second'])
    expect(move('core', 3, 'open')).toEqual(['second', 'slower', 'denser', 'third', 'core'])
  })

  it('asks for nothing when nothing changes', () => {
    expect(move('core', 0)).toBeNull()
    // The last variation, a step down: there is no sibling below it.
    expect(move('denser', 3)).toBeNull()
    expect(move('elsewhere', 0)).toBeNull()
  })
})

describe('a task about a board', () => {
  it('runs under the key the backend reads its answer by', () => {
    const key = labTaskKey('propose-trials', 'lab', fix('t1', 'sweep'))
    expect(key).toBe('propose-trials:lab:lab:t1:fix:sweep')
    expect(boardOfLabTask(key)).toBe('lab')
    expect(aroundOfLabTask(key)).toBe('t1')
    expect(aroundOfLabTask(labTaskKey('propose-trials', 'lab', sweep(6, 'a: b')))).toBeNull()
  })
})

describe('the lab in the profile', () => {
  const config = studio().profile.config

  it('finds the action, where trials go, and what an experiment is made of', () => {
    expect(labActionOf(config, 'experiment')?.key).toBe('propose-trials')
    expect(labActionOf(config, 'song')).toBeUndefined()
    expect(harvestKindsOf(config, 'experiment')).toEqual(['song'])
    expect(labKindsFor(config, 'song')).toEqual(['experiment'])
    expect(labKindsFor(config, 'video')).toEqual([])
  })
})
