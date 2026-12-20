/*
 * What the two drawings of the canon share (v0.143, FR-18 18.4): the card
 * among its neighbours beside an open card, and the map of the whole canon
 * (`map.ts`, `GraphMap`) - the ring, the words cut to fit, and what a node of
 * each kind wears.
 */

/** A point on the drawing. */
export interface Spot {
  x: number
  y: number
}

/** Around one card: `count` others on a ring, evenly, the first at the top;
 *  the ring is `down` from top to middle where that is not its radius. */
export function ring(count: number, radius: number, centre: Spot, down = radius): Spot[] {
  return Array.from({ length: count }, (_, at) => {
    const angle = -Math.PI / 2 + (2 * Math.PI * at) / Math.max(1, count)
    return { x: centre.x + radius * Math.cos(angle), y: centre.y + down * Math.sin(angle) }
  })
}

/** A label cut to fit beside a line: the whole of it is in the tooltip. */
export function clipped(text: string, most = 14): string {
  return text.length > most ? `${text.slice(0, most - 1)}…` : text
}

/** The palette roles a node may wear, one per kind of card in the
 *  profile's order, round again after the last. */
const TONES = [
  'fill-accent-soft stroke-accent',
  'fill-info-soft stroke-info',
  'fill-good-soft stroke-good',
  'fill-warn-soft stroke-warn',
  'fill-bad-soft stroke-bad',
] as const

/** What a node of this kind wears: its fill and its ring. */
export function toneOf(kind: string, kinds: readonly string[]): string {
  const at = kinds.indexOf(kind)
  return at < 0 ? 'fill-soft stroke-line-2' : TONES[at % TONES.length]!
}
