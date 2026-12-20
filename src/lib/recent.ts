import { fromSpace, keepInSpace } from '@/lib/spaceStore'

/**
 * The works you have opened lately, newest first.
 *
 * A list of everything answers "what exists"; this answers "what am I working
 * on", which is a different and much shorter question. In practice a person
 * returns to the same three or four works for days and then never opens them
 * again, so the useful list is short and recency-ordered rather than complete.
 *
 * Kept on the machine for the space (ADR 0141) rather than in the database on
 * purpose: it is not a fact about the work, it is a fact about this machine's
 * use of it, and it must not travel to another device when the two are merged
 * in a later major. Until v0.245 one list served every space, and offered the
 * works of one channel in another.
 */

/** A work worth offering again. */
export interface Recent {
  id: string
  title: string
}

/** How many are kept: as many as the dashboard shows. Past ten the list stops
 * being recognisable at a glance, which is the only thing it is for -
 * anything longer is what the search box is. */
export const RECENT_LIMIT = 10

const RECENT = 'recent'

/**
 * Put a work at the front of the list.
 *
 * Opening something already in the list moves it to the front rather than
 * adding it twice, so the list stays a set ordered by recency. The title is
 * stored alongside the id because the list has to be drawn before anything is
 * fetched — and a renamed work simply shows its old name until it is opened
 * again, which is cheaper than a lookup for every entry on every open.
 */
export function remember(list: Recent[], entry: Recent): Recent[] {
  const rest = list.filter((held) => held.id !== entry.id)
  return [entry, ...rest].slice(0, RECENT_LIMIT)
}

/** Drop a work from the list — what deleting one has to do, so the list never
 * offers something that is gone. */
export function forget(list: Recent[], id: string): Recent[] {
  return list.filter((held) => held.id !== id)
}

export function loadRecent(): Recent[] {
  // Filtered rather than rejected wholesale: one malformed entry should cost
  // that entry, not the whole list.
  return (fromSpace(RECENT, isList) ?? []).filter(isRecent).slice(0, RECENT_LIMIT)
}

export function saveRecent(list: Recent[]): void {
  keepInSpace(RECENT, list.slice(0, RECENT_LIMIT))
}

const isList = (value: unknown): value is unknown[] => Array.isArray(value)

function isRecent(value: unknown): value is Recent {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  const candidate = value as Record<string, unknown>
  return (
    typeof candidate.id === 'string' && candidate.id !== '' && typeof candidate.title === 'string'
  )
}

/**
 * Record that a work was opened.
 *
 * Reads the stored list, moves this work to the front and writes it back — the
 * whole exchange, so a caller cannot hold a stale copy and overwrite a newer
 * entry with it. Cheap enough to do on every open: the list is ten entries.
 */
export function noteOpened(entry: Recent): void {
  saveRecent(remember(loadRecent(), entry))
}

/** Drop a work that no longer exists, so the list never offers it. */
export function noteDeleted(id: string): void {
  saveRecent(forget(loadRecent(), id))
}
