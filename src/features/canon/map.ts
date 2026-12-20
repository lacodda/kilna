import {
  forceCollide,
  forceLink,
  forceManyBody,
  forceSimulation,
  forceX,
  forceY,
  type SimulationNodeDatum,
} from 'd3-force'
import type { Spot } from '@/features/canon/graph'
import type { CanonLink, CardSummary, Layer } from '@/lib/api/types'

/*
 * The map of the canon (v0.143, redrawn in v0.248, ADR 0143): where the cards
 * stand, which of them a filter or a card's surroundings leave, how the map is
 * looked at, and which names have room. Plain functions with no randomness of
 * their own - the same cards and relations land in the same places on every
 * opening, so a person who learned where a hero stands finds them there again,
 * and a test can say so.
 *
 * A distance on the map is a pixel of the window at the map's own size.
 */

/** Two cards joined, whatever number of relations stands between them. */
export interface Tie {
  /** The two ids in their own order: one tie for a pair. */
  key: string
  a: string
  b: string
  links: CanonLink[]
}

/** The relations gathered by the pair they join, in the order they were drawn. */
export function tiesOf(links: readonly CanonLink[]): Tie[] {
  const ties = new Map<string, Tie>()
  for (const link of links) {
    const [a, b] =
      link.from_id < link.to_id ? [link.from_id, link.to_id] : [link.to_id, link.from_id]
    const key = `${a}:${b}`
    const held = ties.get(key)
    if (held === undefined) ties.set(key, { key, a, b, links: [link] })
    else held.links.push(link)
  }
  return [...ties.values()]
}

/** What `id` is told of the card at the other end: the words the relation
 *  uses from this side, or the other side's where only those were written. */
export function wordsFrom(tie: Tie, id: string): string {
  return tie.links
    .map((link) =>
      link.from_id === id ? (link.label ?? link.back_label) : (link.back_label ?? link.label),
    )
    .filter((words): words is string => words !== null && words !== '')
    .join(' · ')
}

/** How many cards each card is tied to. */
export function degreesOf(ties: readonly Tie[]): Map<string, number> {
  const degrees = new Map<string, number>()
  for (const { a, b } of ties) {
    degrees.set(a, (degrees.get(a) ?? 0) + 1)
    degrees.set(b, (degrees.get(b) ?? 0) + 1)
  }
  return degrees
}

/** What a relation of no kind goes by among the kinds: a word, since a switch
 *  in a row of them cannot stand for the empty one. */
export const NO_KIND = '(none)'

/** What is left off the map: kinds of card and of relation, and layers. */
export interface Hidden {
  kinds: readonly string[]
  relations: readonly string[]
  layers: readonly Layer[]
}

/**
 * The cards and the relations a filter leaves: a card of a kind and a layer
 * that show, a relation of a kind and a layer that show between two of those.
 */
export function shownOf(
  cards: readonly CardSummary[],
  links: readonly CanonLink[],
  hidden: Hidden,
): { cards: CardSummary[]; links: CanonLink[] } {
  const kept = cards.filter(
    (card) => !hidden.kinds.includes(card.kind) && !hidden.layers.includes(card.layer),
  )
  const ids = new Set(kept.map((card) => card.id))
  return {
    cards: kept,
    links: links.filter(
      (link) =>
        ids.has(link.from_id) &&
        ids.has(link.to_id) &&
        !hidden.relations.includes(link.kind ?? NO_KIND) &&
        !hidden.layers.includes(link.layer),
    ),
  }
}

/** The cards within `steps` relations of `id`, itself among them, and how
 *  many relations away each is. */
export function around(ties: readonly Tie[], id: string, steps: number): Map<string, number> {
  const beside = new Map<string, string[]>()
  for (const { a, b } of ties) {
    beside.set(a, [...(beside.get(a) ?? []), b])
    beside.set(b, [...(beside.get(b) ?? []), a])
  }
  const found = new Map([[id, 0]])
  let edge = [id]
  for (let step = 1; step <= steps; step++) {
    const next: string[] = []
    for (const one of edge) {
      for (const other of beside.get(one) ?? []) {
        if (found.has(other)) continue
        found.set(other, step)
        next.push(other)
      }
    }
    edge = next
  }
  return found
}

/** The room a card takes: its node, and a name under it. */
const ROOM = 46
/** Between two cards of the block with no relations. */
const CELL = { width: 104, height: 64 }

interface Body extends SimulationNodeDatum {
  id: string
  x: number
  y: number
}

/** Where a card starts from: a place read off its id rather than off its
 *  number in the list, so a card added does not send every other elsewhere. */
function startOf(id: string, spread: number): Spot {
  let hash = 2166136261
  for (const char of id) hash = Math.imul(hash ^ (char.codePointAt(0) ?? 0), 16777619) >>> 0
  const angle = ((hash & 0xffff) / 0x10000) * 2 * Math.PI
  const radius = Math.sqrt((hash >>> 16) / 0x10000) * spread
  return { x: Math.cos(angle) * radius * 1.4, y: Math.sin(angle) * radius }
}

/**
 * Where every card stands. The related ones by their relations: each pulls its
 * two cards together, every card pushes the others off and keeps room for its
 * name. A card related to eighty others pulls on each of them less, or they
 * would all stand on it. Wider than tall, as the window is.
 *
 * The cards with no relation at all stand apart, in rows under the rest and in
 * the order they were given: strewn round the edge, as the same forces leave
 * them, they read as the far end of something.
 *
 * `centre` is held in the middle: the card whose surroundings these are.
 */
export function layout(
  ids: readonly string[],
  ties: readonly Tie[],
  centre?: string,
): Map<string, Spot> {
  const degrees = degreesOf(ties)
  const tied = ids.filter((id) => degrees.has(id) || id === centre)
  const loose = ids.filter((id) => !degrees.has(id) && id !== centre)
  const placed = new Map<string, Spot>()

  const spread = ROOM * Math.sqrt(tied.length)
  const bodies: Body[] = tied.map((id) => ({ id, ...startOf(id, spread) }))
  const steps = tied.length > 500 ? 120 : 240
  const middle = bodies.find((body) => body.id === centre)
  if (middle !== undefined) Object.assign(middle, { x: 0, y: 0, fx: 0, fy: 0 })
  forceSimulation(bodies)
    .force(
      'ties',
      forceLink<Body, { source: string; target: string }>(
        ties.map(({ a, b }) => ({ source: a, target: b })),
      )
        .id((body) => body.id)
        .distance(ROOM * 2),
    )
    .force('room', forceCollide<Body>(ROOM).iterations(2))
    .force('push', forceManyBody<Body>().strength(-260).distanceMax(900))
    .force('wide', forceX<Body>(0).strength(0.045))
    .force('tall', forceY<Body>(0).strength(0.085))
    .stop()
    // As many steps as it takes to settle, and fewer of a very large canon,
    // where each takes longer than all of a small one's.
    .alphaDecay(1 - Math.pow(0.001, 1 / steps))
    .tick(steps)
  for (const { id, x, y } of bodies) placed.set(id, { x, y })

  if (loose.length > 0) {
    const box = boundsOf(placed.values())
    const across = Math.max(box.right - box.left, CELL.width * 8)
    const columns = Math.min(loose.length, Math.max(1, Math.floor(across / CELL.width)))
    const left = (box.left + box.right) / 2 - ((columns - 1) * CELL.width) / 2
    const top = placed.size === 0 ? 0 : box.bottom + CELL.height * 2
    loose.forEach((id, at) =>
      placed.set(id, {
        x: left + (at % columns) * CELL.width,
        y: top + Math.floor(at / columns) * CELL.height,
      }),
    )
  }
  return placed
}

export interface Bounds {
  left: number
  top: number
  right: number
  bottom: number
}

/** The box the spots stand in; nothing at the middle when there are none. */
export function boundsOf(spots: Iterable<Spot>): Bounds {
  let box: Bounds | null = null
  for (const { x, y } of spots) {
    box =
      box === null
        ? { left: x, top: y, right: x, bottom: y }
        : {
            left: Math.min(box.left, x),
            top: Math.min(box.top, y),
            right: Math.max(box.right, x),
            bottom: Math.max(box.bottom, y),
          }
  }
  return box ?? { left: 0, top: 0, right: 0, bottom: 0 }
}

export interface Size {
  width: number
  height: number
}

/** How the map is looked at: where its own zero is in the window's box, and
 *  how many pixels one of its own takes. */
export interface Camera {
  x: number
  y: number
  scale: number
}

/** As far as the map is drawn out and in. */
const FAR = 0.1
const NEAR = 2.5
const held = (scale: number, far = FAR) => Math.min(NEAR, Math.max(far, scale))

/** The camera that shows all of `spots` in the middle of a box, no nearer than
 *  the map's own size: three cards do not need to fill the window. */
export function fitted(spots: Iterable<Spot>, size: Size): Camera {
  const box = boundsOf(spots)
  // Room for a node and its name at every edge.
  const margin = { across: 64, down: 40 }
  const scale = held(
    Math.min(
      1,
      (size.width - 2 * margin.across) / Math.max(1, box.right - box.left),
      (size.height - 2 * margin.down) / Math.max(1, box.bottom - box.top),
    ),
  )
  return {
    scale,
    x: size.width / 2 - ((box.left + box.right) / 2) * scale,
    y: size.height / 2 - ((box.top + box.bottom) / 2) * scale,
  }
}

/** Nearer or farther by `factor`, with what is under `at` staying under it, and
 *  no farther than `far`. */
export function zoomed(camera: Camera, factor: number, at: Spot, far?: number): Camera {
  const scale = held(camera.scale * factor, far)
  const by = scale / camera.scale
  return { scale, x: at.x - (at.x - camera.x) * by, y: at.y - (at.y - camera.y) * by }
}

/** Where a spot of the map is in the window's box. */
export function seenAt(camera: Camera, spot: Spot): Spot {
  return { x: camera.x + spot.x * camera.scale, y: camera.y + spot.y * camera.scale }
}

/** The camera moved by no more than it takes for `spot` to be in view. */
export function bringing(camera: Camera, spot: Spot, size: Size): Camera {
  const margin = { across: Math.min(90, size.width / 4), down: Math.min(70, size.height / 4) }
  const { x, y } = seenAt(camera, spot)
  const into = (at: number, from: number, to: number) => Math.min(to, Math.max(from, at)) - at
  return {
    ...camera,
    x: camera.x + into(x, margin.across, size.width - margin.across),
    y: camera.y + into(y, margin.down, size.height - margin.down),
  }
}

/** How large a card's node is drawn: larger the more it is tied to, and
 *  larger nearer - but never a speck, and never a plate. */
export function radiusOf(degree: number, scale: number): number {
  const own = 12 + Math.min(12, Math.sqrt(degree) * 1.6)
  return own * Math.min(1.25, Math.max(0.55, scale))
}

/** Words with a place of their own on the map: a name under its node, what a
 *  relation says in the middle of its line. */
export interface Words {
  id: string
  /** The middle of them, and their top. */
  x: number
  top: number
  text: string
  /** Drawn whatever it lies on: the card looked at always says its name. */
  always?: boolean
}

/** A card's node, as what a name must not lie on. */
export interface Node extends Spot {
  id: string
  radius: number
}

/** About how wide a letter of a name is: they are laid out before anything is
 *  drawn, and a few pixels either way only move a name in or out. */
const LETTER = 6.6
export const LINE = 16

/**
 * The words there is room for, given in the order of what matters most: each
 * is drawn unless it would lie on others drawn before it, or on a node. Drawn
 * out, a map of two hundred cards keeps the names of its largest; nearer, the
 * rest come up.
 */
export function withRoom(words: readonly Words[], nodes: readonly Node[]): Set<string> {
  const given = new Set<string>()
  const taken: Bounds[] = nodes.map(({ x, y, radius }) => ({
    left: x - radius,
    top: y - radius,
    right: x + radius,
    bottom: y + radius,
  }))
  for (const { id, x, top, text, always } of words) {
    const half = (text.length * LETTER) / 2
    const box = { left: x - half, top, right: x + half, bottom: top + LINE }
    const free = taken.every(
      (other) =>
        box.left >= other.right ||
        other.left >= box.right ||
        box.top >= other.bottom ||
        other.top >= box.bottom,
    )
    if (!free && always !== true) continue
    taken.push(box)
    given.add(id)
  }
  return given
}

export type Direction = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown'

/** The card an arrow leads to from `from`: the nearest one that way, one
 *  straight ahead before one off to the side. */
export function towards(
  spots: ReadonlyMap<string, Spot>,
  from: string,
  direction: Direction,
): string | undefined {
  const here = spots.get(from)
  if (here === undefined) return undefined
  let best: { id: string; cost: number } | undefined
  for (const [id, spot] of spots) {
    if (id === from) continue
    const dx = spot.x - here.x
    const dy = spot.y - here.y
    const [ahead, aside] =
      direction === 'ArrowLeft'
        ? [-dx, dy]
        : direction === 'ArrowRight'
          ? [dx, dy]
          : direction === 'ArrowUp'
            ? [-dy, dx]
            : [dy, dx]
    if (ahead <= 0 || Math.abs(aside) > ahead * 2) continue
    const cost = ahead + Math.abs(aside) * 2
    if (best === undefined || cost < best.cost) best = { id, cost }
  }
  return best?.id
}

/** The cards a typed name finds, by the name and the other names. */
export function namedLike(cards: readonly CardSummary[], needle: string): string[] {
  const wanted = needle.trim().toLocaleLowerCase()
  if (wanted === '') return []
  const says = (words: string | null) => words?.toLocaleLowerCase().includes(wanted) === true
  return cards.filter((card) => says(card.title) || card.aliases.some(says)).map((card) => card.id)
}
