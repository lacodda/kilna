import { useSyncExternalStore } from 'react'
import type { MixtapeItem } from '@/lib/api/types'

/*
 * The player's queue (v1.34, ADR 0189): works in the order they are to be
 * heard. A work and not a path - which of its sounds plays is found when its
 * turn comes, so a take finished in the meantime is the one that is heard.
 *
 * The list says what will play: mixing it moves the rows, and nothing is
 * drawn at random behind them. What was played stays, marked by where the
 * queue stands.
 */

export interface QueueItem {
  /** Its own: the same work may stand in the queue twice. */
  key: string
  workId: string
  title: string
  /** The name of the sound that was chosen, when one was. */
  file?: string
}

/** What is put in it. */
export type Queued = Omit<QueueItem, 'key'>

export type Repeat = 'off' | 'all' | 'one'

export interface QueueState {
  items: readonly QueueItem[]
  /** The one whose turn it is, or was last; null before the first. */
  at: string | null
  repeat: Repeat
  /** How many times something was asked to start: what the runner follows. */
  turn: number
}

const EMPTY: QueueState = { items: [], at: null, repeat: 'off', turn: 0 }
const place = (space: string) => `kilna.queue.${space}`

let state: QueueState = EMPTY
let space: string | null = null
const listeners = new Set<() => void>()

function change(next: Partial<QueueState>): void {
  state = { ...state, ...next }
  if (space !== null) {
    const { items, at, repeat } = state
    try {
      localStorage.setItem(place(space), JSON.stringify({ items, at, repeat }))
    } catch {
      // Not stored is not "not applied".
    }
  }
  listeners.forEach((hear) => hear())
}

const isItem = (one: unknown): one is QueueItem => {
  if (typeof one !== 'object' || one === null) return false
  const { key, workId, title, file } = one as Record<string, unknown>
  return (
    [key, workId, title].every((said) => typeof said === 'string') &&
    (file === undefined || typeof file === 'string')
  )
}

/** The queue of a space, as it was left there. */
export function openQueue(id: string): void {
  if (space === id) return
  space = id
  state = { ...EMPTY, turn: state.turn }
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(place(id)) ?? 'null')
    if (typeof kept === 'object' && kept !== null) {
      const { items, at, repeat } = kept as Record<string, unknown>
      const read = Array.isArray(items) ? items.filter(isItem) : []
      state = {
        ...state,
        items: read,
        at: read.find((one) => one.key === at)?.key ?? null,
        repeat: repeat === 'all' || repeat === 'one' ? repeat : 'off',
      }
    }
  } catch {
    // Storage refused, or not ours to read: an empty queue.
  }
  listeners.forEach((hear) => hear())
}

export const readQueue = (): QueueState => state
export const useQueue = (): QueueState =>
  useSyncExternalStore((hear) => {
    listeners.add(hear)
    return () => {
      listeners.delete(hear)
    }
  }, readQueue)

const keyed = (items: readonly Queued[]): QueueItem[] =>
  items.map((one) => ({ ...one, key: crypto.randomUUID() }))
const placeOf = (key: string | null): number => state.items.findIndex((one) => one.key === key)

/** Put works after the one that plays, or after all of them. Answers the key
 *  of the first. */
export function enqueue(items: readonly Queued[], where: 'next' | 'end'): string | null {
  const added = keyed(items)
  const from = where === 'end' ? state.items.length : placeOf(state.at) + 1
  change({ items: state.items.toSpliced(from, 0, ...added) })
  return added[0]?.key ?? null
}

/** Another list in place of this one, from its first. */
export function replaceQueue(items: readonly Queued[]): void {
  const added = keyed(items)
  change({ items: added, at: added[0]?.key ?? null, turn: state.turn + 1 })
}

/** Give one its turn. */
export const startAt = (key: string): void => change({ at: key, turn: state.turn + 1 })

/** Where a step from here leads, round the end when all of it repeats. */
export function beyond({ items, at, repeat }: QueueState, by: 1 | -1): QueueItem | undefined {
  const to = items.findIndex((one) => one.key === at) + by
  if (repeat === 'all' && items.length > 0) return items[(to + items.length) % items.length]
  return items[to]
}

/** Go on to the next one, or back. Answers whether there was one. */
export function stepQueue(by: 1 | -1): boolean {
  const to = beyond(state, by)
  if (to === undefined) return false
  startAt(to.key)
  return true
}

/** Take one out. When it is the one whose turn it is, the queue stands before
 *  what followed it. */
export function unqueue(key: string): void {
  const from = placeOf(key)
  if (from === -1) return
  change({
    items: state.items.toSpliced(from, 1),
    at: state.at === key ? (state.items[from - 1]?.key ?? null) : state.at,
  })
}

export function moveQueued(key: string, to: number): void {
  const one = state.items.find((item) => item.key === key)
  if (one === undefined) return
  change({ items: state.items.filter((item) => item !== one).toSpliced(to, 0, one) })
}

/** Empty it. Answers the way back. */
export function clearQueue(): () => void {
  const { items, at } = state
  change({ items: [], at: null })
  return () => change({ items, at })
}
export const setRepeat = (repeat: Repeat): void => change({ repeat })

/** Mix what is still ahead; what was heard and what plays stay where they are. */
export function mixQueue(random: () => number = Math.random): void {
  const from = placeOf(state.at) + 1
  const ahead = state.items.slice(from)
  for (let last = ahead.length - 1; last > 0; last--) {
    const with_ = Math.floor(random() * (last + 1))
    const held = ahead[last]!
    ahead[last] = ahead[with_]!
    ahead[with_] = held
  }
  change({ items: [...state.items.slice(0, from), ...ahead] })
}

export const asMixtape = (items: readonly QueueItem[]): MixtapeItem[] =>
  items.map(({ workId, file }) => ({ work_id: workId, ...(file === undefined ? {} : { file }) }))

/** For the tests: as a start of the window finds it. */
export const forgetQueue = (): void => {
  state = EMPTY
  space = null
}
