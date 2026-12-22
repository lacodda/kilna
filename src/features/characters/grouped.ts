import { boundsOf, layout, type Bounds, type Tie } from '@/features/canon/map'
import type { Spot } from '@/features/canon/graph'
import type { Company } from '@/lib/characters'

/** Round the characters of a group: their nodes and names, and the group's own
 *  name over them. */
const ROUND = { across: 78, over: 58, under: 48 }
/** Between two groups. */
const GAP = 28

/** A group's place on the map. */
export interface Framed extends Bounds {
  key: string
}

/**
 * Where the characters stand when they stand by groups: each group laid out by
 * the relations inside it, and the groups put in rows, in their order, about
 * half as wide again as they are tall - as the window is.
 */
export function framed(
  companies: readonly Company[],
  ties: readonly Tie[],
): { spots: Map<string, Spot>; frames: Framed[] } {
  const blocks = companies.map(({ key, people }) => {
    const ids = people.map((one) => one.card.id)
    const own = new Set(ids)
    const spots = layout(
      ids,
      ties.filter((tie) => own.has(tie.a) && own.has(tie.b)),
    )
    const box = boundsOf(spots.values())
    return {
      key,
      spots,
      box,
      width: box.right - box.left + 2 * ROUND.across,
      height: box.bottom - box.top + ROUND.over + ROUND.under,
    }
  })
  const area = blocks.reduce((sum, one) => sum + (one.width + GAP) * (one.height + GAP), 0)
  const across = Math.max(Math.sqrt(area * 1.6), ...blocks.map((one) => one.width))

  const spots = new Map<string, Spot>()
  const frames: Framed[] = []
  let left = 0
  let top = 0
  let tallest = 0
  for (const block of blocks) {
    if (left > 0 && left + block.width > across) {
      left = 0
      top += tallest + GAP
      tallest = 0
    }
    for (const [id, spot] of block.spots) {
      spots.set(id, {
        x: left + ROUND.across + spot.x - block.box.left,
        y: top + ROUND.over + spot.y - block.box.top,
      })
    }
    frames.push({
      key: block.key,
      left,
      top,
      right: left + block.width,
      bottom: top + block.height,
    })
    left += block.width + GAP
    tallest = Math.max(tallest, block.height)
  }
  return { spots, frames }
}
