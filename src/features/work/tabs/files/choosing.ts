/**
 * Where the keyboard and the band go among a work's files (v0.263, wish
 * 10057): worked out from the boxes the files stand in, so the grid, the
 * list and the table are walked the same way and a group's heading between
 * two rows is no stop.
 */

/** A box on the screen, as `getBoundingClientRect` gives one. */
export interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

/** The keys that walk the files. */
export const STEPS = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End'] as const
export type Step = (typeof STEPS)[number]

export const isStep = (key: string): key is Step => (STEPS as readonly string[]).includes(key)

/** How far apart two edges may be and still be one row. */
const ROW = 2

const across = (box: Box) => (box.left + box.right) / 2

/** Of the boxes at `row`, the one whose middle is nearest `x`. */
function nearest(boxes: Box[], row: number[], x: number): number | undefined {
  let best: number | undefined
  let gap = Infinity
  for (const at of row) {
    const box = boxes[at]
    if (box === undefined) continue
    const off = Math.abs(across(box) - x)
    if (off < gap) [best, gap] = [at, off]
  }
  return best
}

/**
 * The file a key moves to from the one at `at`, or none where the files
 * end. In a list and a table up and down are the file before and after,
 * and left and right go nowhere. In a grid left and right are the file
 * before and after, and up and down the row above or below, to the file
 * nearest across - a short last row is reached from the column above it.
 */
export function stepFrom(boxes: Box[], at: number, step: Step, grid: boolean): number | undefined {
  const last = boxes.length - 1
  if (last < 0) return undefined
  if (step === 'Home') return 0
  if (step === 'End') return last
  const before = at > 0 ? at - 1 : undefined
  const after = at < last ? at + 1 : undefined
  if (!grid) {
    if (step === 'ArrowUp') return before
    if (step === 'ArrowDown') return after
    return undefined
  }
  if (step === 'ArrowLeft') return before
  if (step === 'ArrowRight') return after
  const here = boxes[at]
  if (here === undefined) return undefined
  const placed = boxes.map((box, index) => ({ box, index }))
  if (step === 'ArrowDown') {
    const below = placed.filter(({ box }) => box.top >= here.bottom - ROW)
    if (below.length === 0) return undefined
    const top = Math.min(...below.map(({ box }) => box.top))
    const row = below.filter(({ box }) => box.top <= top + ROW).map(({ index }) => index)
    return nearest(boxes, row, across(here))
  }
  const above = placed.filter(({ box }) => box.bottom <= here.top + ROW)
  if (above.length === 0) return undefined
  const bottom = Math.max(...above.map(({ box }) => box.bottom))
  const row = above.filter(({ box }) => box.bottom >= bottom - ROW).map(({ index }) => index)
  return nearest(boxes, row, across(here))
}

/** Whether two boxes share any of the screen: a band takes a file it
 *  touches, as a file manager's does. */
export const touches = (a: Box, b: Box) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

/** The box between two corners, whichever way the band was drawn. */
export function between(from: { x: number; y: number }, to: { x: number; y: number }): Box {
  return {
    left: Math.min(from.x, to.x),
    top: Math.min(from.y, to.y),
    right: Math.max(from.x, to.x),
    bottom: Math.max(from.y, to.y),
  }
}
