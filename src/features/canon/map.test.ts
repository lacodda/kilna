import { describe, expect, it } from 'vitest'
import type { CanonLink, CardSummary } from '@/lib/api/types'
import {
  around,
  boundsOf,
  bringing,
  degreesOf,
  fitted,
  layout,
  namedLike,
  NO_KIND,
  seenAt,
  shownOf,
  tiesOf,
  towards,
  withRoom,
  wordsFrom,
  zoomed,
} from './map'

const link = (from: string, to: string, more: Partial<CanonLink> = {}): CanonLink => ({
  id: `${from}-${to}`,
  profile_id: 'p',
  from_id: from,
  to_id: to,
  kind: 'friend',
  label: null,
  back_label: null,
  layer: 'public',
  created_at: '',
  updated_at: '',
  ...more,
})
const card = (id: string, more: Partial<CardSummary> = {}): CardSummary => ({
  id,
  kind: 'character',
  title: id,
  work_id: null,
  work_title: null,
  layer: 'public',
  aliases: [],
  facts: 0,
  drafts: 0,
  open: 0,
  portrait: null,
  updated_at: '',
  ...more,
})

// v0.248, ADR 0143: the map of the canon, without drawing it.
describe('the map of the canon', () => {
  it('draws one line for a pair, whatever stands between them', () => {
    const ties = tiesOf([link('a', 'b'), link('b', 'a', { id: 'back' }), link('b', 'c')])
    expect(ties.map((tie) => [tie.key, tie.links.length])).toEqual([
      ['a:b', 2],
      ['b:c', 1],
    ])
    expect(degreesOf(ties)).toEqual(
      new Map([
        ['a', 1],
        ['b', 2],
        ['c', 1],
      ]),
    )
  })

  it('says a relation from the side it is looked at from', () => {
    const [tie] = tiesOf([link('a', 'b', { label: 'neighbour', back_label: 'first listener' })])
    expect(wordsFrom(tie!, 'a')).toBe('neighbour')
    expect(wordsFrom(tie!, 'b')).toBe('first listener')
    const [half] = tiesOf([link('a', 'b', { label: 'sister' })])
    expect(wordsFrom(half!, 'b')).toBe('sister')
  })

  it('leaves off a relation with a card that does not show, or of a kind or layer let go', () => {
    const cards = [card('a'), card('b', { kind: 'location' }), card('c', { layer: 'inWorks' })]
    const links = [link('a', 'b'), link('a', 'c', { kind: null }), link('b', 'c')]
    const left = (hidden: Partial<Parameters<typeof shownOf>[2]>) => {
      const shown = shownOf(cards, links, { kinds: [], relations: [], layers: [], ...hidden })
      return [shown.cards.map((one) => one.id), shown.links.map((one) => one.id)]
    }
    expect(left({})).toEqual([
      ['a', 'b', 'c'],
      ['a-b', 'a-c', 'b-c'],
    ])
    expect(left({ kinds: ['location'] })).toEqual([['a', 'c'], ['a-c']])
    expect(left({ relations: [NO_KIND] })).toEqual([
      ['a', 'b', 'c'],
      ['a-b', 'b-c'],
    ])
    expect(left({ layers: ['inWorks'] })).toEqual([['a', 'b'], ['a-b']])
  })

  it('goes one step round a card, or two', () => {
    const ties = tiesOf([link('a', 'b'), link('b', 'c'), link('c', 'd'), link('a', 'e')])
    expect([...around(ties, 'a', 1).keys()].sort()).toEqual(['a', 'b', 'e'])
    expect(around(ties, 'a', 2).get('c')).toBe(2)
    expect(around(ties, 'a', 2).has('d')).toBe(false)
    expect([...around(ties, 'alone', 2).keys()]).toEqual(['alone'])
  })

  it('lays the same canon out the same way, with room for every name', () => {
    const ids = Array.from({ length: 40 }, (_, at) => `card-${String(at)}`)
    const ties = tiesOf(ids.slice(1, 30).map((id, at) => link(ids[at % 4]!, id)))
    const once = layout(ids, ties)
    expect([...once]).toEqual([...layout(ids, ties)])
    expect(once.size).toBe(40)
    const spots = [...once.values()]
    const nearest = Math.min(
      ...spots.flatMap((one, at) =>
        spots.slice(at + 1).map((other) => Math.hypot(one.x - other.x, one.y - other.y)),
      ),
    )
    expect(nearest).toBeGreaterThan(50)
  })

  it('stands the cards related to nothing in rows under the rest', () => {
    const placed = layout(['a', 'b', 'c', 'd'], tiesOf([link('a', 'b')]))
    const related = boundsOf([placed.get('a')!, placed.get('b')!])
    expect(placed.get('c')!.y).toBeGreaterThan(related.bottom)
    expect(placed.get('d')!.y).toBe(placed.get('c')!.y)
    expect(placed.get('d')!.x).toBeGreaterThan(placed.get('c')!.x)
  })

  it('holds the card looked round in the middle', () => {
    const placed = layout(['a', 'b', 'c'], tiesOf([link('a', 'b'), link('a', 'c')]), 'a')
    expect(placed.get('a')).toEqual({ x: 0, y: 0 })
    expect(layout(['alone'], [], 'alone').get('alone')).toEqual({ x: 0, y: 0 })
  })

  it('frames all of it in the middle, no larger than it is', () => {
    const size = { width: 1000, height: 600 }
    const wide = fitted(
      [
        { x: -2000, y: 0 },
        { x: 2000, y: 100 },
      ],
      size,
    )
    expect(wide.scale).toBeLessThan(0.25)
    expect(seenAt(wide, { x: 0, y: 50 })).toEqual({ x: 500, y: 300 })
    expect(fitted([{ x: 5, y: 5 }], size).scale).toBe(1)
  })

  it('draws nearer what is under the pointer, and stops at its ends', () => {
    const camera = { x: 10, y: 20, scale: 1 }
    const at = { x: 300, y: 200 }
    const under = { x: (at.x - camera.x) / camera.scale, y: (at.y - camera.y) / camera.scale }
    const near = zoomed(camera, 1.5, at)
    expect(near.scale).toBe(1.5)
    expect(seenAt(near, under)).toEqual(at)
    expect(zoomed(camera, 100, at).scale).toBe(zoomed(camera, 1000, at).scale)
  })

  it('moves over for a card out of view, and stays for one in it', () => {
    const camera = { x: 0, y: 0, scale: 1 }
    const size = { width: 800, height: 600 }
    expect(bringing(camera, { x: 400, y: 300 }, size)).toEqual(camera)
    const moved = bringing(camera, { x: 1200, y: 300 }, size)
    expect(seenAt(moved, { x: 1200, y: 300 }).x).toBe(710)
    expect(moved.y).toBe(0)
  })

  it('draws the names there is room for, the first given first', () => {
    const nodes = [
      { id: 'a', x: 0, y: 0, radius: 10 },
      { id: 'b', x: 20, y: 0, radius: 10 },
      { id: 'c', x: 400, y: 0, radius: 10 },
    ]
    const names = nodes.map((node) => ({ id: node.id, x: node.x, top: 12, text: 'Lighthouse' }))
    expect([...withRoom(names, nodes)]).toEqual(['a', 'c'])
    expect([...withRoom(names.toReversed(), nodes)]).toEqual(['c', 'b'])
    const held = names.map((name) => ({ ...name, always: name.id === 'b' }))
    expect([...withRoom(held, nodes)]).toEqual(['a', 'b', 'c'])
  })

  it('goes by an arrow to the card that way', () => {
    const spots = new Map([
      ['here', { x: 0, y: 0 }],
      ['right', { x: 100, y: 10 }],
      ['aslant', { x: 60, y: 90 }],
      ['up', { x: 10, y: -80 }],
    ])
    expect(towards(spots, 'here', 'ArrowRight')).toBe('right')
    expect(towards(spots, 'here', 'ArrowDown')).toBe('aslant')
    expect(towards(spots, 'here', 'ArrowUp')).toBe('up')
    expect(towards(spots, 'here', 'ArrowLeft')).toBeUndefined()
  })

  it('finds a card by its name or another of its names', () => {
    const cards = [
      card('Keeper', { aliases: ['Old Tom'] }),
      card('River'),
      card('x', { title: null }),
    ]
    expect(namedLike(cards, ' old ')).toEqual(['Keeper'])
    expect(namedLike(cards, 'RIV')).toEqual(['River'])
    expect(namedLike(cards, ' ')).toEqual([])
  })
})
