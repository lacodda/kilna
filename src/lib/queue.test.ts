import { beforeEach, describe, expect, it } from 'vitest'
import {
  asMixtape,
  clearQueue,
  enqueue,
  forgetQueue,
  mixQueue,
  moveQueued,
  openQueue,
  readQueue,
  replaceQueue,
  setRepeat,
  startAt,
  stepQueue,
  unqueue,
} from '@/lib/queue'

const store = new Map<string, string>()
const work = (title: string) => ({ workId: title.toLowerCase(), title })
const titles = () => readQueue().items.map((one) => one.title)
const now = () => readQueue().items.find((one) => one.key === readQueue().at)?.title
const keyOf = (title: string) => readQueue().items.find((one) => one.title === title)!.key

beforeEach(() => {
  store.clear()
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => store.set(key, value),
    },
  })
  forgetQueue()
  openQueue('one')
})

describe('the queue', () => {
  it('puts a work after the one that plays, or after all of them', () => {
    replaceQueue([work('A'), work('B')])
    enqueue([work('C')], 'end')
    enqueue([work('D')], 'next')
    expect(titles()).toEqual(['A', 'D', 'B', 'C'])
    expect(now()).toBe('A')
  })

  it('stops after the last, and goes round when all of it repeats', () => {
    replaceQueue([work('A'), work('B')])
    expect(stepQueue(1)).toBe(true)
    expect(stepQueue(1)).toBe(false)
    expect(now()).toBe('B')
    setRepeat('all')
    expect(stepQueue(1)).toBe(true)
    expect(now()).toBe('A')
    expect(stepQueue(-1)).toBe(true)
    expect(now()).toBe('B')
  })

  it('goes on from its place when the one that plays is taken out', () => {
    replaceQueue([work('A'), work('B'), work('C')])
    startAt(keyOf('B'))
    unqueue(keyOf('B'))
    stepQueue(1)
    expect(now()).toBe('C')
    startAt(keyOf('A'))
    unqueue(keyOf('A'))
    expect(readQueue().at).toBeNull()
    stepQueue(1)
    expect(now()).toBe('C')
  })

  it('mixes what is ahead and leaves what was heard and what plays', () => {
    replaceQueue(['A', 'B', 'C', 'D', 'E'].map(work))
    stepQueue(1)
    mixQueue(() => 0)
    expect(titles()).toEqual(['A', 'B', 'D', 'E', 'C'])
    expect(now()).toBe('B')
  })

  it('moves a row and keeps whose turn it is', () => {
    replaceQueue(['A', 'B', 'C'].map(work))
    moveQueued(keyOf('A'), 2)
    expect(titles()).toEqual(['B', 'C', 'A'])
    expect(now()).toBe('A')
  })

  it('is kept for each space, and comes back when emptied by mistake', () => {
    replaceQueue([work('A'), { ...work('B'), file: 'mix.wav' }])
    setRepeat('one')
    openQueue('two')
    expect(titles()).toEqual([])
    openQueue('one')
    expect(titles()).toEqual(['A', 'B'])
    expect(readQueue().repeat).toBe('one')
    expect(asMixtape(readQueue().items)).toEqual([
      { work_id: 'a' },
      { work_id: 'b', file: 'mix.wav' },
    ])
    const back = clearQueue()
    expect(titles()).toEqual([])
    back()
    expect(titles()).toEqual(['A', 'B'])
    expect(now()).toBe('A')
  })

  it('reads nothing out of what it did not write', () => {
    store.set('kilna.queue.two', '{"items":[{"key":1},"x",{"key":"k","workId":"w","title":"W"}]}')
    openQueue('two')
    expect(titles()).toEqual(['W'])
    store.set('kilna.queue.three', 'not json')
    openQueue('three')
    expect(titles()).toEqual([])
  })
})
