import { useQuery } from '@tanstack/react-query'
import { queries } from '@/lib/query/queries'
import { NodeFace } from '@/features/canon/NodeFace'
import type { KeyboardEvent } from 'react'
import { useTranslation } from 'react-i18next'
import type { CardView, Relation } from '@/lib/api/types'
import { cardKindsOf } from '@/lib/canon'
import { CanonGlyph } from '@/lib/canonIcon'
import { useProfile } from '@/lib/useProfile'
import { clipped, ring, toneOf } from '@/features/canon/graph'
import { LINE, withRoom, type Words } from '@/features/canon/map'

const WIDTH = 264
const HEIGHT = 224
/** A node's radius. */
const NODE = 13
const RADIUS = { across: 100, down: 84 }
/** Nodes the ring has room for, each with its name under it. */
const ROUND = 10

/**
 * The card among the cards it is related to (v0.143, FR-18 18.4): itself in
 * the middle, the others on a ring, a line with the first words of its
 * relation where there is room for them. A node wears its kind's glyph and colour; pressing one opens it,
 * and its tooltip says the whole relation and who may know of it.
 *
 * A card related to eighty others drew eighty nodes one on another (until
 * v0.248): the ring takes as many as it has room for, the nearest kinds of
 * relation first - in the profile's order, where family stands before a place
 * - and the last node says how many more there are and opens them on the map.
 */
export function MiniGraph({
  view,
  onOpen,
  onAll,
}: {
  view: CardView
  onOpen: (id: string) => void
  /** Show everything round the card on the map of the canon. */
  onAll: () => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const kinds = cardKindsOf(config)
  // One node a card, however many relations stand between the two.
  const others: { id: string; relations: Relation[] }[] = []
  for (const relation of view.relations) {
    const held = others.find((one) => one.id === relation.other_id)
    if (held === undefined) others.push({ id: relation.other_id, relations: [relation] })
    else held.relations.push(relation)
  }
  const order = (config.relation_kinds ?? []).map((one) => one.key)
  const near = (relations: Relation[]) =>
    Math.min(
      ...relations.map(({ link }) => {
        const at = order.indexOf(link.kind ?? '')
        return at < 0 ? order.length : at
      }),
    )
  const cards = useQuery(queries.cardsMatching({})).data
  const faceOf = (id: string) => cards?.find((one) => one.id === id)?.portrait ?? null
  const over = others.length > ROUND
  const shown = over
    ? others.toSorted((a, b) => near(a.relations) - near(b.relations)).slice(0, ROUND - 1)
    : others
  const centre = { x: WIDTH / 2, y: HEIGHT / 2 }
  // Lifted by half a name: the lowest node has its own under it.
  const middle = { x: centre.x, y: centre.y - 8 }
  const spots = ring(shown.length + (over ? 1 : 0), RADIUS.across, middle, RADIUS.down)
  const onKey = (press: () => void) => (event: KeyboardEvent) => {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      press()
    }
  }
  // What a relation says, two thirds of the way along its line: the lines run
  // together at the middle, and their words would lie there in a heap.
  const named = (relation: Relation) => clipped(relation.other_title ?? t('canon.untitled'))
  const names: Words[] = shown.map(({ id, relations }, at) => ({
    id,
    x: spots[at]!.x,
    top: spots[at]!.y + NODE,
    text: named(relations[0]!),
    always: true,
  }))
  const said: Words[] = shown.map(({ id, relations }, at) => ({
    id: `said-${id}`,
    x: middle.x + (spots[at]!.x - middle.x) * 0.6,
    top: middle.y + (spots[at]!.y - middle.y) * 0.6 - LINE / 2,
    text: clipped(
      relations
        .map((relation) => relation.label)
        .filter((label) => label !== null && label !== '')
        .join(' · '),
      16,
    ),
  }))
  const given = withRoom(
    [...names, ...said.filter((words) => words.text !== '')],
    [middle, ...spots].map((spot, at) => ({ id: String(at), ...spot, radius: NODE })),
  )
  const rest = t('canon.graphRest', { count: others.length - shown.length })

  return (
    <svg
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      className="w-full"
      role="group"
      aria-label={t('canon.graphOf', { title: view.card.title ?? t('canon.untitled') })}
    >
      {shown.map((other, at) => (
        <line
          key={`line-${other.id}`}
          x1={middle.x}
          y1={middle.y}
          x2={spots[at]!.x}
          y2={spots[at]!.y}
          className="stroke-line-2"
          strokeWidth={1}
        />
      ))}
      {said
        .filter((words) => given.has(words.id))
        .map((words) => (
          <text
            key={words.id}
            x={words.x}
            y={words.top + LINE - 5}
            textAnchor="middle"
            strokeWidth={3}
            strokeLinejoin="round"
            className="fill-faint stroke-raise text-2xs [paint-order:stroke]"
          >
            {words.text}
          </text>
        ))}
      <g>
        <circle
          cx={middle.x}
          cy={middle.y}
          r={17}
          strokeWidth={2}
          className={toneOf(view.card.kind, kinds)}
        />
        {faceOf(view.card.id) !== null ? (
          <NodeFace portrait={faceOf(view.card.id)!} x={middle.x} y={middle.y} radius={17} />
        ) : (
          <CanonGlyph
            kind={config.note_kinds?.find((kind) => kind.key === view.card.kind)}
            x={middle.x - 8}
            y={middle.y - 8}
            width={16}
            height={16}
            className="text-text"
          />
        )}
      </g>
      {shown.map((other, at) => {
        const spot = spots[at]!
        const first = other.relations[0]!
        const kind = config.note_kinds?.find((one) => one.key === first.other_kind)
        const title = first.other_title ?? t('canon.untitled')
        const face = faceOf(other.id)
        const said = other.relations
          .map((relation) =>
            [relation.label, t(`canon.layer.long.${relation.link.layer}`)]
              .filter((part) => part !== null && part !== '')
              .join(' · '),
          )
          .join('; ')
        return (
          <g
            key={other.id}
            role="link"
            tabIndex={0}
            aria-label={`${title} · ${said}`}
            className="cursor-pointer outline-none focus-visible:[&>circle]:stroke-[3]"
            onClick={() => onOpen(other.id)}
            onKeyDown={onKey(() => onOpen(other.id))}
          >
            <title>{`${title} · ${said}`}</title>
            <circle
              cx={spot.x}
              cy={spot.y}
              r={NODE}
              strokeWidth={1.5}
              className={toneOf(first.other_kind, kinds)}
            />
            {face !== null ? (
              <NodeFace portrait={face} x={spot.x} y={spot.y} radius={NODE} />
            ) : (
              <CanonGlyph
                kind={kind}
                x={spot.x - 7}
                y={spot.y - 7}
                width={14}
                height={14}
                className="text-text"
              />
            )}
            <text x={spot.x} y={spot.y + 24} textAnchor="middle" className="fill-dim text-2xs">
              {names[at]!.text}
            </text>
          </g>
        )
      })}
      {over && (
        <g
          role="link"
          tabIndex={0}
          aria-label={rest}
          className="cursor-pointer outline-none focus-visible:[&>circle]:stroke-[3]"
          onClick={onAll}
          onKeyDown={onKey(onAll)}
        >
          <title>{rest}</title>
          <circle
            cx={spots.at(-1)!.x}
            cy={spots.at(-1)!.y}
            r={NODE}
            strokeWidth={1.5}
            className="fill-soft stroke-line-2"
          />
          <text
            x={spots.at(-1)!.x}
            y={spots.at(-1)!.y + 4}
            textAnchor="middle"
            className="fill-text font-mono text-2xs"
          >
            {`+${String(others.length - shown.length)}`}
          </text>
        </g>
      )}
    </svg>
  )
}
