import { describe, expect, it } from 'vitest'
import type { CoverIdea } from '@/lib/api/types'
import { keepLook, lastLook, lookedAt } from '@/lib/boardLook'

const idea = (id: string, day: string, source: CoverIdea['source'] = 'ai') =>
  ({ id, source, created_at: `2026-09-${day}T10:00:00Z` }) as CoverIdea

/** A store of one machine, empty until something is kept. */
function machine() {
  const held = new Map<string, string>()
  return {
    getItem: (key: string) => held.get(key) ?? null,
    setItem: (key: string, value: string) => void held.set(key, value),
  }
}

describe('what is new on a board', () => {
  it('marks nothing on a board never looked at', () => {
    expect(lookedAt(undefined, [idea('a', '20')])).toEqual({
      upto: '2026-09-20T10:00:00Z',
      fresh: [],
    })
  })

  it('marks the first ideas to land on a board that was open and empty', () => {
    const empty = lookedAt(undefined, [])
    expect(lookedAt(empty, [idea('a', '20'), idea('b', '20')]).fresh).toEqual(['a', 'b'])
  })

  it('gives the same answer when the same board is looked at again', () => {
    const before = lookedAt(undefined, [idea('a', '20')])
    const board = [idea('a', '20'), idea('b', '21')]
    const look = lookedAt(before, board)
    expect(look.fresh).toEqual(['b'])
    expect(lookedAt(look, board)).toEqual(look)
  })

  it('lets later ideas take the badge over, and a person’s own never wear it', () => {
    const look = { upto: '2026-09-20T10:00:00Z', fresh: ['a'] }
    const board = [idea('a', '20'), idea('mine', '21', 'own'), idea('copy', '21', 'sibling')]
    expect(lookedAt(look, board).fresh).toEqual(['a'])
    expect(lookedAt(look, [...board, idea('c', '22', 'refined')]).fresh).toEqual(['c'])
  })

  it('outlives the window, and forgets the board looked at longest ago', () => {
    const store = machine()
    for (let index = 0; index <= 200; index += 1) {
      keepLook(`work-${index}`, { upto: String(index), fresh: [] }, store)
    }
    expect(lastLook('work-0', store)).toBeUndefined()
    expect(lastLook('work-200', store)).toEqual({ upto: '200', fresh: [] })
    store.setItem('kilna.cover.boards', 'not json')
    expect(lastLook('work-200', store)).toBeUndefined()
  })
})
