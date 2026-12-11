import type { CSSProperties } from 'react'

/**
 * A work's cover, until it has a real one.
 *
 * Every work gets a gradient derived from its id, so a card is recognisable at a
 * glance and stays the same colour for as long as the work exists. Deriving it
 * rather than storing it means nothing has to be migrated when real covers
 * arrive in v0.38 — the gradient simply becomes the fallback.
 *
 * The palette is the mockup's: seven pairs, each a saturated hue falling into a
 * dark violet, so a row of covers reads as one family rather than a paint chart.
 */
const GRADIENTS: readonly (readonly [string, string])[] = [
  ['#8a2f68', '#2b1f4e'],
  ['#b4562e', '#4e1f35'],
  ['#2e7a8c', '#1f2b4e'],
  ['#5f6672', '#23202b'],
  ['#3f8a5e', '#1f3b4e'],
  ['#9e3f8a', '#1f2140'],
  ['#7a5abf', '#20163a'],
]

/**
 * Stable index for an id.
 *
 * A plain multiply-and-add hash: ids are uuids, so there is nothing to defend
 * against here beyond giving neighbouring works different colours.
 */
function pick(id: string): number {
  let hash = 0
  for (let index = 0; index < id.length; index += 1) {
    hash = (hash * 31 + id.charCodeAt(index)) >>> 0
  }
  return hash % GRADIENTS.length
}

/** `background` value for a work's cover. */
export function coverFor(id: string): string {
  const [from, to] = GRADIENTS[pick(id)] ?? GRADIENTS[0]!
  return `linear-gradient(135deg, ${from}, ${to} 70%)`
}

/**
 * The cover's leading colour alone, for places a gradient cannot go — a
 * border, an outline. Same id, same colour as the cover it stands for.
 */
export function accentFor(id: string): string {
  const [from] = GRADIENTS[pick(id)] ?? GRADIENTS[0]!
  return from
}

/**
 * A work's cover as a `background` value: the picture when it has one, the
 * gradient when it has not.
 *
 * The gradient stays underneath rather than being replaced. A picture still
 * loading, or one whose file went missing under the workspace, then shows
 * the colour the work has always had instead of a white hole — and a cover
 * with transparency sits on its own work's colour.
 *
 * `src` is a URL the webview can fetch, not a path on disk: a file becomes
 * one through `fileSrc`. Quotes and backslashes in it are escaped as a CSS
 * string — `CSS.escape` is for identifiers and would mangle a URL.
 */
export function coverImageFor(id: string, src: string | undefined): string {
  const gradient = coverFor(id)
  if (src === undefined) return gradient
  const quoted = src.replaceAll('\\', '\\\\').replaceAll('"', '\\"')
  return `url("${quoted}") center / cover no-repeat, ${gradient}`
}

/**
 * A cover as the ground of an element. Out of the forcing of a contrast theme
 * (v0.180): the system takes a gradient away, and a work with no picture of
 * its own would be an empty box where the others have theirs.
 */
export function coverStyle(id: string, src: string | undefined): CSSProperties {
  return { background: coverImageFor(id, src), forcedColorAdjust: 'none' }
}
