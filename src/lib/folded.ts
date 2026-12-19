import { useSyncExternalStore } from 'react'

/*
 * Which sections of the constructors are folded (v0.135, FR-07 7.3): one
 * memory for the whole application - a person who folds the mark on one
 * cover does not want it open on the next - kept in this window's storage
 * and announced to every section that shows it. Storage that cannot be read
 * or written (a private window) folds nothing and forgets quietly.
 */

const STORAGE_KEY = 'kilna.folded'
const CHANGED = 'kilna:folded'

function read(): string {
  try {
    return localStorage.getItem(STORAGE_KEY) ?? '[]'
  } catch {
    return '[]'
  }
}

function folded(raw: string): readonly string[] {
  try {
    const list: unknown = JSON.parse(raw)
    return Array.isArray(list) ? list.filter((one): one is string => typeof one === 'string') : []
  } catch {
    return []
  }
}

function subscribe(onChange: () => void): () => void {
  window.addEventListener(CHANGED, onChange)
  return () => window.removeEventListener(CHANGED, onChange)
}

/** Whether the section `id` is folded, and the switch that folds it. */
export function useFolded(id: string): [boolean, (fold: boolean) => void] {
  // The raw string is the snapshot: stable between changes, so React does
  // not see a new value on every read.
  const raw = useSyncExternalStore(subscribe, read, () => '[]')
  const isFolded = folded(raw).includes(id)
  const setFolded = (fold: boolean) => {
    const rest = folded(read()).filter((one) => one !== id)
    const next = fold ? [...rest, id] : rest
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
    } catch {
      // Not remembered: the section still folds for as long as it is shown.
    }
    window.dispatchEvent(new Event(CHANGED))
  }
  return [isFolded, setFolded]
}

/**
 * Every folded id at once, and the switch that folds or unfolds several -
 * "fold all" over a card's sections (v0.142, FR-18 18.3). The same memory
 * as `useFolded`.
 */
export function useFoldedAll(): [
  ReadonlySet<string>,
  (ids: readonly string[], fold: boolean) => void,
] {
  const raw = useSyncExternalStore(subscribe, read, () => '[]')
  const setFolded = (ids: readonly string[], fold: boolean) => {
    const rest = folded(read()).filter((one) => !ids.includes(one))
    const next = fold ? [...rest, ...ids] : rest
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
    } catch {
      // Not remembered: the sections still fold for as long as they show.
    }
    window.dispatchEvent(new Event(CHANGED))
  }
  return [new Set(folded(raw)), setFolded]
}

/*
 * A column of sections with one open at a time (v0.234). Every section of the
 * cover's constructor stood open at once, 4236 px of them under a list that
 * held the top; a closed one now says what is chosen in it, and opening one
 * closes the one before. Which is open is remembered per column, beside the
 * folded ones.
 */

const OPEN_KEY = 'kilna.open'

function readOpen(): string {
  try {
    return localStorage.getItem(OPEN_KEY) ?? '{}'
  } catch {
    return '{}'
  }
}

function openIn(raw: string, group: string): string | null | undefined {
  try {
    const held: unknown = JSON.parse(raw)
    if (typeof held !== 'object' || held === null) return undefined
    const id = (held as Record<string, unknown>)[group]
    return typeof id === 'string' || id === null ? id : undefined
  } catch {
    return undefined
  }
}

/** The one section of `group` that is open - `first` until one is chosen,
 *  null when all are shut - and the switch that opens another. */
export function useOneOpen(
  group: string,
  first: string | null,
): [string | null, (id: string | null) => void] {
  const raw = useSyncExternalStore(subscribe, readOpen, () => '{}')
  const held = openIn(raw, group)
  const setOpen = (id: string | null) => {
    try {
      const all = JSON.parse(readOpen()) as Record<string, string | null>
      localStorage.setItem(OPEN_KEY, JSON.stringify({ ...all, [group]: id }))
    } catch {
      // Not remembered, and not opened: there is nowhere to say it.
    }
    window.dispatchEvent(new Event(CHANGED))
  }
  return [held === undefined ? first : held, setOpen]
}
