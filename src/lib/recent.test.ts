// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from 'vitest'
import {
  forget,
  loadRecent,
  noteDeleted,
  noteOpened,
  RECENT_LIMIT,
  remember,
  saveRecent,
  type Recent,
} from './recent'
import { enterSpace, forgetSpace, keepInSpace } from '@/lib/spaceStore'

beforeEach(() => {
  localStorage.clear()
  forgetSpace()
})

const work = (id: string, title = `Work ${id}`): Recent => ({ id, title })

describe('remember', () => {
  it('puts a new work at the front', () => {
    expect(remember([work('a')], work('b'))).toEqual([work('b'), work('a')])
  })

  it('moves one already in the list rather than adding it twice', () => {
    const list = [work('a'), work('b'), work('c')]
    expect(remember(list, work('c'))).toEqual([work('c'), work('a'), work('b')])
  })

  it('takes the newer title when a work comes back renamed', () => {
    const list = [work('a', 'Old name')]
    expect(remember(list, work('a', 'New name'))).toEqual([work('a', 'New name')])
  })

  it('drops the oldest past the limit', () => {
    let list: Recent[] = []
    for (let n = 0; n < RECENT_LIMIT + 3; n += 1) list = remember(list, work(String(n)))

    expect(list).toHaveLength(RECENT_LIMIT)
    // The newest is first and the three oldest are gone.
    expect(list[0]?.id).toBe(String(RECENT_LIMIT + 2))
    expect(list.map((held) => held.id)).not.toContain('0')
  })

  it('does not change the list it was given', () => {
    const list = [work('a')]
    remember(list, work('b'))
    expect(list).toEqual([work('a')])
  })
})

describe('forget', () => {
  it('drops the work named', () => {
    expect(forget([work('a'), work('b')], 'a')).toEqual([work('b')])
  })

  it('leaves the list alone when the work is not in it', () => {
    expect(forget([work('a')], 'z')).toEqual([work('a')])
  })
})

describe('the stored list', () => {
  it('starts empty', () => {
    expect(loadRecent()).toEqual([])
  })

  it('comes back as it was left', () => {
    const list = [work('a'), work('b')]
    saveRecent(list)
    expect(loadRecent()).toEqual(list)
  })

  it("is each space's own: the works of one are not offered in another", () => {
    enterSpace('first')
    noteOpened(work('a'))
    enterSpace('second')
    expect(loadRecent()).toEqual([])
    noteOpened(work('b'))
    enterSpace('first')
    expect(loadRecent()).toEqual([work('a')])
  })

  it('drops one malformed entry rather than the whole list', () => {
    keepInSpace('recent', [work('a'), { id: 7 }, work('b'), null, { title: 'no id' }])
    expect(loadRecent()).toEqual([work('a'), work('b')])
  })

  it('refuses a stored value that is not a list', () => {
    keepInSpace('recent', { id: 'a', title: 'b' })
    expect(loadRecent()).toEqual([])
    keepInSpace('recent', null)
    expect(loadRecent()).toEqual([])
  })

  it('refuses an entry with an empty id', () => {
    // It would render a link to `/works/`, which is the list, not a work.
    keepInSpace('recent', [{ id: '', title: 'Nowhere' }])
    expect(loadRecent()).toEqual([])
  })

  it('holds no more than the limit, whatever is in storage', () => {
    const many = Array.from({ length: RECENT_LIMIT + 5 }, (_, n) => work(String(n)))
    keepInSpace('recent', many)
    expect(loadRecent()).toHaveLength(RECENT_LIMIT)
  })
})

describe('noting what happened to a work', () => {
  it('puts an opened work at the front of what is stored', () => {
    saveRecent([work('a'), work('b')])
    noteOpened(work('b'))
    expect(loadRecent()).toEqual([work('b'), work('a')])
  })

  it('drops a deleted work from what is stored', () => {
    saveRecent([work('a'), work('b')])
    noteDeleted('a')
    expect(loadRecent()).toEqual([work('b')])
  })
})
