import { today } from '@/lib/month'

/**
 * What the window keeps for the space it has open (ADR 0141): where it was
 * left, what each screen was left showing, the works opened lately.
 *
 * Kept by the space, because what is kept names its rows - a note's address,
 * a status of its craft - and one channel is left on December while another
 * is left on a song. Kept on the machine rather than in the space: it is how
 * this window was left, not a fact about the works, and it must not travel
 * with the space to another computer.
 *
 * Until v0.245 it was the session's: closing the window, or an update, was
 * the end of it, and every morning began on the dashboard, the calendar on
 * this month. Each value is written with the day it was kept on, for the few
 * that grow old (`useLastingState`'s `still`), and read back through a guard,
 * so one an older build wrote, or one of the wrong shape, is the default
 * instead.
 */

const PREFIX = 'kilna.at.'

/** The space the window is in; none until the app has read which. */
let space: string | undefined

const slot = (name: string, of = space) => `${PREFIX}${of ?? ''}.${name}`

/** The space the window is in, as far as what is kept goes. */
export const spaceKept = (): string | undefined => space

/**
 * Into a space: what is kept from here on is this one's. `carried` goes
 * along from the one left (v0.236) - the month the calendar is on is true of
 * the window rather than of a space: December is looked at in five channels
 * one after another.
 */
export function enterSpace(id: string, carried: readonly string[] = []): void {
  if (id === space) return
  try {
    for (const name of carried) {
      const raw = localStorage.getItem(slot(name))
      if (raw === null) localStorage.removeItem(slot(name, id))
      else localStorage.setItem(slot(name, id), raw)
    }
  } catch {
    // Storage full or blocked: the space opens on what it was left with.
  }
  space = id
}

/** Out of every space. For tests: each opens a window of its own. */
export function forgetSpace(): void {
  space = undefined
}

/**
 * What the space kept under `name`, if it reads as `valid` says - and, where
 * it can grow old, if it is `still` worth reading, kept on the day it was.
 */
export function fromSpace<T>(
  name: string,
  valid: (value: unknown) => value is T,
  still?: (value: T, keptOn: string) => boolean,
): T | undefined {
  try {
    const raw = localStorage.getItem(slot(name))
    if (raw === null) return undefined
    const kept: unknown = JSON.parse(raw)
    if (typeof kept !== 'object' || kept === null) return undefined
    const { value, day } = kept as { value?: unknown; day?: unknown }
    if (!valid(value)) return undefined
    if (still !== undefined && !still(value, isString(day) ? day : '')) return undefined
    return value
  } catch {
    return undefined
  }
}

/** Keeps `value` for the space under `name`. */
export function keepInSpace(name: string, value: unknown): void {
  try {
    localStorage.setItem(slot(name), JSON.stringify({ value, day: today() }))
  } catch {
    // Storage full or blocked: the screen still works, it just forgets.
  }
}

export const isString = (value: unknown): value is string => typeof value === 'string'

export const isBoolean = (value: unknown): value is boolean => typeof value === 'boolean'

export const isStringOrNull = (value: unknown): value is string | null =>
  value === null || typeof value === 'string'

export const isNumbers = (value: unknown): value is number[] =>
  Array.isArray(value) && value.every((item) => typeof item === 'number')

export const isStrings = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === 'string')

/** One of a fixed set of words. */
export const oneOf =
  <T extends string>(...words: readonly T[]) =>
  (value: unknown): value is T =>
    typeof value === 'string' && (words as readonly string[]).includes(value)
