import { useSyncExternalStore } from 'react'

/**
 * The commands kept in the title bar (v1.30), by their ids and in the order
 * they stand. On the machine and not on the space, as the rail's width is:
 * what a hand reaches for is a habit of the person, whatever they are making.
 *
 * An id nothing answers to now - the score of a work, with no work open - is
 * kept and not drawn: it comes back with what declares it.
 */
const STORAGE_KEY = 'kilna.pinned'

/** As many as the bar holds in the narrowest window, beside what is in it. */
export const PINNED_MOST = 6

function stored(): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]')
    if (!Array.isArray(kept)) return []
    const ids = kept.filter((id): id is string => typeof id === 'string')
    return [...new Set(ids)].slice(0, PINNED_MOST)
  } catch {
    // Storage refused, or not ours to read: nothing is pinned.
    return []
  }
}

let pinned: string[] | null = null
const listeners = new Set<() => void>()

const read = (): string[] => (pinned ??= stored())

function keep(next: string[]): void {
  pinned = next
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
  } catch {
    // Not stored is not "not applied".
  }
  listeners.forEach((hear) => hear())
}

const subscribe = (hear: () => void) => {
  listeners.add(hear)
  return () => {
    listeners.delete(hear)
  }
}

export const usePinned = (): readonly string[] => useSyncExternalStore(subscribe, read)

/** Pin a command after the others, or let it go. False when the bar holds no
 *  more. */
export const togglePinned = (id: string): boolean => {
  const now = read()
  if (now.includes(id)) keep(now.filter((one) => one !== id))
  else if (now.length < PINNED_MOST) keep([...now, id])
  else return false
  return true
}

/** Put `id` in the place of `other`, a neighbour on the bar: the ones between
 *  them that are not drawn now stay where they were. */
export const swapPinned = (id: string, other: string): void => {
  keep(read().map((one) => (one === id ? other : one === other ? id : one)))
}

/** For the tests: read storage again, as a start does. */
export const forgetPinned = (): void => {
  pinned = null
}
