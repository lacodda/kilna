/*
 * Arrows over a grid of cards (v1.6). The grid wraps by the width it has, so
 * what is above a card is read off the screen rather than counted: the
 * nearest card of the row before it.
 */

/** Where a card stands. */
export interface Place {
  left: number
  top: number
}

const ARROWS = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End']

/** Cards whose tops differ by less than this stand in one row. */
const SAME_ROW = 4

/**
 * The index an arrow leads to from `at`: `at` itself where there is nothing
 * that way, `undefined` for a key that is no arrow.
 */
export function stepIn(places: readonly Place[], at: number, key: string): number | undefined {
  if (!ARROWS.includes(key)) return undefined
  const last = places.length - 1
  if (key === 'Home') return 0
  if (key === 'End') return last
  if (key === 'ArrowLeft') return Math.max(0, at - 1)
  if (key === 'ArrowRight') return Math.min(last, at + 1)
  const here = places[at]
  if (here === undefined) return at
  const down = key === 'ArrowDown'
  const beyond = places
    .map((place, index) => ({ ...place, index }))
    .filter(({ top }) => (down ? top - here.top : here.top - top) > SAME_ROW)
  if (beyond.length === 0) return at
  const row = beyond.reduce(
    (nearest, { top }) => (down ? Math.min(nearest, top) : Math.max(nearest, top)),
    down ? Infinity : -Infinity,
  )
  return beyond
    .filter(({ top }) => Math.abs(top - row) <= SAME_ROW)
    .reduce((best, one) =>
      Math.abs(one.left - here.left) < Math.abs(best.left - here.left) ? one : best,
    ).index
}

/** The places of a grid's cards as they are on the screen. */
export const placesOf = (cards: readonly HTMLElement[]): Place[] =>
  cards.map((card) => {
    const { left, top } = card.getBoundingClientRect()
    return { left, top }
  })
