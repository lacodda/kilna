/**
 * What lasts until the window closes (v0.195): a screen's state that a new
 * visit finds as the last one left it, not only the way back.
 *
 * The calendar is the screen it is for. Left on January to open a work, and
 * come to again from the rail, it stood on December - the history kept the
 * entry's month (ADR 0114), but a new visit is a new entry. Planning a month
 * is done over many visits, so the month, the pane and the filters last the
 * session, as the catalogue's filter does; closing the window is the reset.
 *
 * Kept in `sessionStorage` as JSON and read back through a guard, so a value
 * an older build wrote, or one of the wrong shape, is the default instead.
 * The hooks over it are in `lib/session`.
 */

/** What the session kept under `name`, if it reads as `valid` says. */
export function fromSession<T>(name: string, valid: (value: unknown) => value is T): T | undefined {
  try {
    const raw = sessionStorage.getItem(`${PREFIX}${name}`)
    if (raw === null) return undefined
    const parsed: unknown = JSON.parse(raw)
    return valid(parsed) ? parsed : undefined
  } catch {
    return undefined
  }
}

/** Keeps `value` for the session under `name`. */
export function keepForSession(name: string, value: unknown): void {
  try {
    sessionStorage.setItem(`${PREFIX}${name}`, JSON.stringify(value))
  } catch {
    // Storage full or blocked: the screen still works, it just forgets.
  }
}

/**
 * Forgets what the session kept, but for `names` (v0.236): into another space
 * go the month and how it is looked at, and not the filters, which are words
 * of the craft behind.
 */
export function forgetSession(names: readonly string[]): void {
  try {
    for (const key of Object.keys(sessionStorage)) {
      if (key.startsWith(PREFIX) && !names.includes(key.slice(PREFIX.length))) {
        sessionStorage.removeItem(key)
      }
    }
  } catch {
    // Storage blocked: nothing was kept there to forget.
  }
}

const PREFIX = 'kilna.lasting.'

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
