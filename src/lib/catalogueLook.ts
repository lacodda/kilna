/**
 * How the catalogue draws what it shows (v0.235): as rows to compare by their
 * columns, or as covers to look at. One list either way - the same narrowing,
 * order, groups and ticks.
 */
export const LOOKS = ['table', 'gallery'] as const
export type Look = (typeof LOOKS)[number]

const KEY = 'kilna.catalogue.look'

export function isLook(value: unknown): value is Look {
  return LOOKS.includes(value as Look)
}

/** The look the catalogue was left in, on this machine. */
export function loadLook(): Look {
  try {
    const held = localStorage.getItem(KEY)
    return isLook(held) ? held : 'table'
  } catch {
    return 'table'
  }
}

export function saveLook(look: Look): void {
  try {
    localStorage.setItem(KEY, look)
  } catch {
    // Blocked storage: it opens as the table next time.
  }
}
