import { describe, expect, it } from 'vitest'
import type { Find, PluginFound } from '@/lib/api/types'
import { asks, chosenOf, comes, UNANSWERED, type Answers } from '@/lib/finds'

const found = (title: string): PluginFound => ({
  title,
  url: null,
  date: null,
  note: null,
  numbers: { views: 12 },
  kind: null,
  text: null,
  tags: [],
  meta: {},
})

const find = (title: string, standing: Find['standing'], over: Partial<Find> = {}): Find => ({
  found: found(title),
  standing,
  work: null,
  offered: [],
  since: null,
  placeless: false,
  ...over,
})

const ROWS = [
  find('The night ferry', 'numbers', {
    work: { id: 'w-1', title: 'The night ferry', kind: 'song', day: null },
  }),
  find('Lighthouse (live)', 'choose', {
    offered: [{ id: 'w-2', title: 'Lighthouse', kind: 'song', day: null }],
  }),
  find('Sand and salt', 'new'),
  find('Still water', 'here'),
]

describe('the rows a plugin found', () => {
  it('are brought in but for what is here and what waits for an answer', () => {
    expect(ROWS.map((row, at) => comes(row, at, UNANSWERED))).toEqual([true, false, true, false])
    expect(ROWS.map((row, at) => asks(row, at, UNANSWERED))).toEqual([false, true, false, false])

    const { chosen, numbers, made } = chosenOf(ROWS, UNANSWERED)
    expect(chosen.map((one) => [one.found.title, one.work_id])).toEqual([
      ['The night ferry', 'w-1'],
      ['Sand and salt', null],
    ])
    expect([numbers, made]).toEqual([1, 1])
  })

  it('go where the person said, and not where they took the tick away', () => {
    const said: Answers = {
      off: new Set([0]),
      whose: new Map([[1, { id: 'w-2', title: 'Lighthouse' }]]),
    }
    const { chosen, numbers, made } = chosenOf(ROWS, said)
    expect(chosen.map((one) => [one.found.title, one.work_id])).toEqual([
      ['Lighthouse (live)', 'w-2'],
      ['Sand and salt', null],
    ])
    expect([numbers, made]).toEqual([1, 1])

    const another: Answers = { off: new Set(), whose: new Map([[1, null]]) }
    expect(chosenOf(ROWS, another).made).toBe(2)
  })
})
