import {
  memo,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
} from 'react'
import { useTranslation } from 'react-i18next'
import { Maximize2, Minimize2, Minus, Plus, Scan } from 'lucide-react'
import type { CardSummary, Layer, NoteKind } from '@/lib/api/types'
import { cardKindsOf, LAYERS } from '@/lib/canon'
import { NodeFace } from '@/features/canon/NodeFace'
import { CanonGlyph } from '@/lib/canonIcon'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { clipped, toneOf, type Spot } from '@/features/canon/graph'
import {
  bringing,
  fitted,
  LINE,
  radiusOf,
  towards,
  withRoom,
  wordsFrom,
  zoomed,
  type Bounds,
  type Camera,
  type Direction,
  type Node,
  type Size,
  type Tie,
  type Words,
} from '@/features/canon/map'

interface Props {
  cards: readonly CardSummary[]
  ties: readonly Tie[]
  spots: ReadonlyMap<string, Spot>
  /** How many cards each is tied to, the hidden ones too: a node does not
   *  shrink because a filter is on. */
  degrees: ReadonlyMap<string, number>
  /** The card open beside the map. */
  picked: string | null
  /** The cards the search finds; `null` while nothing is searched for. */
  found: ReadonlySet<string> | null
  /** How the map is looked at; `null` is all of it, whatever the room. */
  camera: Camera | null
  onCamera: (camera: Camera | null) => void
  onPick: (id: string | null) => void
  onOpen: (id: string) => void
  /** The cards with no relation: how many there are, and whether they are on
   *  the map. Left out where there are none to speak of. */
  loose?: { count: number; shown: boolean; onShow: (shown: boolean) => void }
  /** The map on the whole window. */
  staged: boolean
  onStage: (staged: boolean) => void
  /** Boxes some of the cards stand in together, each with its name: the groups
   *  of a map of characters (v1.20). */
  frames?: readonly MapFrame[]
}

export interface MapFrame extends Bounds {
  key: string
  label: string
}

/** Two presses this near each other in time, on one place, are one gesture. */
const TWICE = 500
/** How long the card beside takes to stand, and the map's box to be measured. */
const SETTLED = 80
/** A press that moves by more is the map taken hold of. */
const STILL = 4
/** A step of the buttons and of the keys. */
const STEP = 1.3

/**
 * The map itself: nodes, lines and names, taken hold of and drawn nearer.
 *
 * A press on a card opens it beside the map, two go into it. The second press
 * is told by its place and its time rather than by what it lands on: the first
 * one opens the card at the side, the map is brought over for it, and the
 * second would otherwise land on a neighbour.
 *
 * One stop of the Tab key, whatever the number of cards: the arrows go from
 * card to card the way they stand.
 */
export function GraphMap({
  cards,
  ties,
  spots,
  degrees,
  picked,
  found,
  camera: kept,
  onCamera,
  onPick,
  onOpen,
  loose,
  staged,
  onStage,
  frames,
}: Props) {
  const { t } = useTranslation()
  const drawing = useRef<SVGSVGElement>(null)
  const size = useSizeOf(drawing)
  const shown = useMemo(
    () => [
      ...cards.map((card) => spots.get(card.id)).filter((spot) => spot !== undefined),
      ...(frames ?? []).flatMap(({ left, top, right, bottom }) => [
        { x: left, y: top },
        { x: right, y: bottom },
      ]),
    ],
    [cards, spots, frames],
  )
  const whole = fitted(shown, size)
  const camera = kept ?? whole
  // The map slides to a card it brings into view; held or drawn nearer, it is
  // where the hand is.
  const [gliding, setGliding] = useState(false)
  const look = (next: Camera | null) => {
    setGliding(false)
    onCamera(next)
  }

  const middle = { x: size.width / 2, y: size.height / 2 }
  // Out to where all of it is in view and a little past: farther there is
  // nothing but the ground.
  const nearer = (factor: number, at: Spot = middle) =>
    look(zoomed(camera, factor, at, Math.min(camera.scale, whole.scale * 0.8)))

  // Bound by hand: React listens for the wheel without the right to stop it,
  // and with Ctrl held - a pinch on a touchpad - the window would zoom itself.
  const turn = useEffectEvent((event: WheelEvent) => {
    event.preventDefault()
    const box = drawing.current?.getBoundingClientRect()
    if (box === undefined) return
    // A wheel that speaks in lines, and a pinch, which speaks in small steps.
    const by = event.deltaY * (event.deltaMode === 1 ? 33 : 1) * (event.ctrlKey ? 5 : 1)
    const factor = Math.exp(-by * 0.0015)
    nearer(factor, { x: event.clientX - box.left, y: event.clientY - box.top })
  })
  useEffect(() => {
    const svg = drawing.current
    if (svg === null) return
    const onWheel = (event: WheelEvent) => turn(event)
    svg.addEventListener('wheel', onWheel, { passive: false })
    return () => svg.removeEventListener('wheel', onWheel)
  }, [])

  const press = useRef<{ x: number; y: number; from: Camera; moved: boolean } | null>(null)
  const tapped = useRef<{ id: string | null; x: number; y: number; at: number } | null>(null)
  const down = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return
    press.current = { x: event.clientX, y: event.clientY, from: camera, moved: false }
  }
  const move = (event: PointerEvent<SVGSVGElement>) => {
    const held = press.current
    if (held === null || event.buttons === 0) return
    const dx = event.clientX - held.x
    const dy = event.clientY - held.y
    if (!held.moved) {
      if (Math.hypot(dx, dy) < STILL) return
      held.moved = true
      event.currentTarget.setPointerCapture(event.pointerId)
    }
    look({ ...held.from, x: held.from.x + dx, y: held.from.y + dy })
  }
  const tap = (event: MouseEvent<SVGSVGElement>) => {
    const moved = press.current?.moved === true
    press.current = null
    if (moved) return
    const before = tapped.current
    const now = event.timeStamp
    if (
      before !== null &&
      before.id !== null &&
      now - before.at < TWICE &&
      Math.hypot(event.clientX - before.x, event.clientY - before.y) < STILL * 2
    ) {
      tapped.current = null
      onOpen(before.id)
      return
    }
    const id = cardAt(event.target)
    tapped.current = { id, x: event.clientX, y: event.clientY, at: now }
    choose(id)
  }
  const choose = (id: string | null) => {
    // What was all of the map stays where it is: the card opening beside it
    // takes room from it, and fitted anew it would leave from under the hand.
    if (kept === null && id !== null) onCamera(camera)
    if (id !== picked) onPick(id)
  }

  // A card picked is brought into view, once the card beside it has taken its
  // room: picked by a search, from the card of another, or at the map's edge.
  const bring = useEffectEvent((id: string) => {
    const spot = spots.get(id)
    if (spot === undefined || kept === null) return
    const next = bringing(camera, spot, size)
    if (next.x === camera.x && next.y === camera.y) return
    setGliding(true)
    onCamera(next)
  })
  useEffect(() => {
    if (picked === null) return
    const wait = setTimeout(() => bring(picked), SETTLED)
    return () => clearTimeout(wait)
  }, [picked])

  // The one card the Tab key stops on: the last one stood on, or the open one,
  // or the one the most is tied to.
  const [stood, setStood] = useState<string | null>(null)
  const isShown = (id: string | null): id is string =>
    id !== null && cards.some((card) => card.id === id)
  const stop = isShown(stood) ? stood : isShown(picked) ? picked : mostTied(cards, degrees)

  const keys = (event: KeyboardEvent<SVGSVGElement>) => {
    const id = cardAt(event.target)
    if (event.key === 'Escape') {
      if (picked === null) return
      event.preventDefault()
      onPick(null)
    } else if (event.key === '+' || event.key === '=') nearer(STEP)
    else if (event.key === '-') nearer(1 / STEP)
    else if (event.key === '0') look(null)
    else if (id === null || event.ctrlKey || event.altKey || event.metaKey) return
    else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      if (id === picked) onOpen(id)
      else choose(id)
    } else if (event.key.startsWith('Arrow')) {
      event.preventDefault()
      const visible = new Map(
        cards.flatMap((card) => {
          const spot = spots.get(card.id)
          return spot === undefined ? [] : [[card.id, spot] as const]
        }),
      )
      const next = towards(visible, id, event.key as Direction)
      if (next === undefined) return
      setStood(next)
      drawing.current?.querySelector<SVGGElement>(`[data-card="${CSS.escape(next)}"]`)?.focus()
      const spot = spots.get(next)
      if (spot === undefined) return
      const brought = bringing(camera, spot, size)
      if (brought.x !== camera.x || brought.y !== camera.y) {
        setGliding(true)
        onCamera(brought)
      }
    }
  }

  return (
    <div className="relative flex min-h-0 flex-1">
      <svg
        ref={drawing}
        className="absolute inset-0 size-full cursor-grab touch-none select-none active:cursor-grabbing"
        role="group"
        aria-label={t('canon.graphMap')}
        onPointerDown={down}
        onPointerMove={move}
        onClick={tap}
        onKeyDown={keys}
      >
        <g
          className={cn(gliding && 'motion-safe:transition-transform motion-safe:duration-300')}
          style={{ transform: `translate(${camera.x}px, ${camera.y}px)` }}
        >
          {(frames ?? []).map((frame) => (
            <g key={frame.key} role="group" aria-label={frame.label}>
              <rect
                x={frame.left * camera.scale}
                y={frame.top * camera.scale}
                width={(frame.right - frame.left) * camera.scale}
                height={(frame.bottom - frame.top) * camera.scale}
                rx={14}
                strokeDasharray="5 5"
                className="fill-none stroke-line-2"
              />
              <text
                x={frame.left * camera.scale + 12}
                y={frame.top * camera.scale + 18}
                className="fill-faint text-2xs font-semibold tracking-caption uppercase"
              >
                {frame.label}
              </text>
            </g>
          ))}
          <Scene
            cards={cards}
            ties={ties}
            spots={spots}
            degrees={degrees}
            picked={picked}
            found={found}
            stop={stop}
            onStand={setStood}
            scale={camera.scale}
          />
        </g>
      </svg>
      <div className="pointer-events-none absolute bottom-2 left-3 flex items-center gap-2 text-2xs text-faint">
        <span>
          {[
            t('canon.graphCards', { count: cards.length }),
            t('canon.graphRelations', {
              count: ties.reduce((sum, tie) => sum + tie.links.length, 0),
            }),
          ].join(' · ')}
        </span>
        {loose !== undefined && (
          <Chip
            pressed={loose.shown}
            // All of the map again, with the rows it has gained or lost.
            onPressedChange={(shown) => {
              look(null)
              loose.onShow(shown)
            }}
            count={loose.count}
            title={t('canon.graphLooseHint')}
            className="pointer-events-auto bg-raise"
          >
            {t('canon.graphLoose')}
          </Chip>
        )}
      </div>
      <span className="absolute right-2 bottom-2 flex items-center gap-1 rounded-lg border border-line bg-raise p-0.5">
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('canon.zoomOut')}
          title={t('canon.zoomOut')}
          onClick={() => nearer(1 / STEP)}
        >
          <Minus aria-hidden />
        </Button>
        <span className="w-10 text-center font-mono text-xs text-dim tabular-nums">
          {`${Math.round(camera.scale * 100)}%`}
        </span>
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('canon.zoomIn')}
          title={t('canon.zoomIn')}
          onClick={() => nearer(STEP)}
        >
          <Plus aria-hidden />
        </Button>
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('canon.fitGraph')}
          title={t('canon.fitGraph')}
          disabled={kept === null}
          onClick={() => look(null)}
        >
          <Scan aria-hidden />
        </Button>
        <Button
          variant={staged ? 'soft' : 'icon'}
          size="icon-sm"
          aria-pressed={staged}
          aria-label={staged ? t('canon.unstageGraph') : t('canon.stageGraph')}
          title={staged ? t('canon.unstageGraph') : t('canon.stageGraph')}
          onClick={() => onStage(!staged)}
        >
          {staged ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
        </Button>
      </span>
    </div>
  )
}

/** The card an event landed on. */
function cardAt(target: EventTarget): string | null {
  return (target as Element).closest<SVGGElement>('[data-card]')?.dataset.card ?? null
}

function mostTied(
  cards: readonly CardSummary[],
  degrees: ReadonlyMap<string, number>,
): string | null {
  let best: string | null = null
  for (const { id } of cards) {
    if (best === null || (degrees.get(id) ?? 0) > (degrees.get(best) ?? 0)) best = id
  }
  return best
}

/** The box of an element, as it changes. One never measured - a test draws no
 *  boxes - is taken for a window of an ordinary size. */
function useSizeOf(element: { current: Element | null }): Size {
  const [size, setSize] = useState<Size>({ width: 1000, height: 700 })
  useLayoutEffect(() => {
    const box = element.current
    if (box === null) return
    const measure = () => {
      const { width, height } = box.getBoundingClientRect()
      if (width === 0 || height === 0) return
      setSize((held) => (held.width === width && held.height === height ? held : { width, height }))
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    return () => observer.disconnect()
  }, [element])
  return size
}

/** How a line is drawn, by who may be told of the relation: whole for what is
 *  said anywhere, broken for what is not. */
const DASHES: Record<Layer, string | undefined> = {
  public: undefined,
  internal: '5 4',
  inWorks: '1.5 4',
}

interface SceneProps extends Pick<
  Props,
  'cards' | 'ties' | 'spots' | 'degrees' | 'picked' | 'found'
> {
  stop: string | null
  onStand: (id: string) => void
  scale: number
}

/**
 * What stands on the map at one size of it. Drawn again when that changes, or
 * the cards do, and not while the map is moved: that moves the group it is in.
 */
const Scene = memo(function Scene({
  cards,
  ties,
  spots,
  degrees,
  picked,
  found,
  stop,
  onStand,
  scale,
}: SceneProps) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const kinds = useMemo(() => cardKindsOf(config), [config])
  // The card under the pointer or the keys: its relations show before it is
  // picked.
  const [over, setOver] = useState<string | null>(null)

  const { nodes, names, lines } = useMemo(() => {
    const lit = over ?? picked
    const beside = new Set<string>()
    for (const { a, b } of ties) {
      if (a === lit) beside.add(b)
      if (b === lit) beside.add(a)
    }
    const nodes: (Node & { card: CardSummary; title: string })[] = cards.flatMap((card) => {
      const spot = spots.get(card.id)
      if (spot === undefined) return []
      return [
        {
          id: card.id,
          card,
          title: card.title ?? t('canon.untitled'),
          x: spot.x * scale,
          y: spot.y * scale,
          // A face needs room a glyph does not (v1.21).
          radius: radiusOf(degrees.get(card.id) ?? 0, scale) * (card.portrait === null ? 1 : 1.4),
        },
      ]
    })
    const at = new Map(nodes.map((node) => [node.id, node]))
    const lines = ties.flatMap((tie) => {
      const from = at.get(tie.a)
      const to = at.get(tie.b)
      if (from === undefined || to === undefined) return []
      const side = tie.a === lit ? tie.a : tie.b === lit ? tie.b : null
      return [{ tie, from, to, words: side === null ? null : clipped(wordsFrom(tie, side), 28) }]
    })
    // Who matters most: the card looked at, those it is tied to, what its
    // relations say, what the search found, and the rest by how much is tied
    // to them.
    const rank = (id: string) =>
      id === lit || id === picked ? 0 : beside.has(id) ? 1 : found?.has(id) === true ? 2 : 4
    const asWords = nodes.map((node) => ({
      rank: found !== null && !found.has(node.id) && rank(node.id) > 1 ? null : rank(node.id),
      degree: degrees.get(node.id) ?? 0,
      words: {
        id: node.id,
        x: node.x,
        top: node.y + node.radius + 2,
        text: clipped(node.title, 24),
        always: node.id === lit || node.id === picked,
      } satisfies Words,
    }))
    const said = lines.flatMap(({ tie, from, to, words }) =>
      words === null || words === ''
        ? []
        : [
            {
              rank: 3,
              degree: 0,
              words: {
                id: tie.key,
                x: (from.x + to.x) / 2,
                top: (from.y + to.y) / 2 - LINE / 2,
                text: words,
              } satisfies Words,
            },
          ],
    )
    const given = withRoom(
      [...asWords, ...said]
        .filter((one) => one.rank !== null)
        .sort((one, other) => one.rank! - other.rank! || other.degree - one.degree)
        .map((one) => one.words),
      nodes,
    )
    const names = new Map(
      [...asWords, ...said]
        .filter((one) => given.has(one.words.id))
        .map((one) => [one.words.id, one.words]),
    )
    return { nodes, names, lines }
  }, [cards, ties, spots, degrees, picked, found, over, scale, t])

  return (
    <g
      onPointerOver={(event) => setOver(cardAt(event.target))}
      onPointerLeave={() => setOver(null)}
      onFocus={(event) => {
        const id = cardAt(event.target)
        if (id !== null) onStand(id)
        // A press focuses as well, and the pointer says where it is.
        if (id !== null && event.target.matches(':focus-visible')) setOver(id)
      }}
      onBlur={() => setOver(null)}
    >
      {lines.map(({ tie, from, to, words }) => {
        const layer = LAYERS.find((one) => tie.links.some((link) => link.layer === one))
        const quiet = found !== null && !(found.has(tie.a) && found.has(tie.b))
        return (
          <line
            key={tie.key}
            x1={from.x}
            y1={from.y}
            x2={to.x}
            y2={to.y}
            strokeWidth={words === null ? 1 : 1.5}
            strokeDasharray={layer === undefined ? undefined : DASHES[layer]}
            className={words !== null ? 'stroke-accent' : quiet ? 'stroke-line' : 'stroke-line-2'}
          />
        )
      })}
      {lines.map(({ tie }) => {
        const words = names.get(tie.key)
        return words === undefined ? null : (
          <text
            key={tie.key}
            x={words.x}
            y={words.top + LINE - 4}
            textAnchor="middle"
            strokeWidth={4}
            strokeLinejoin="round"
            className="pointer-events-none fill-dim stroke-raise text-2xs [paint-order:stroke]"
          >
            {words.text}
          </text>
        )
      })}
      {nodes.map((node) => (
        <CardNode
          key={node.id}
          id={node.id}
          x={node.x}
          y={node.y}
          radius={node.radius}
          name={names.get(node.id)?.text}
          face={node.card.portrait}
          label={t('canon.graphNode', {
            title: node.title,
            count: degrees.get(node.id) ?? 0,
          })}
          kind={config.note_kinds?.find((kind) => kind.key === node.card.kind)}
          tone={toneOf(node.card.kind, kinds)}
          picked={node.id === picked}
          quiet={found !== null && !found.has(node.id) && node.id !== picked}
          stop={node.id === stop}
        />
      ))}
    </g>
  )
})

interface NodeProps {
  id: string
  x: number
  y: number
  radius: number
  /** Its name, where there is room for it. */
  name: string | undefined
  label: string
  /** The card's portrait: drawn in the node in place of its kind's glyph. */
  face: string | null
  kind: NoteKind | undefined
  tone: string
  picked: boolean
  /** Not what is being searched for. */
  quiet: boolean
  stop: boolean
}

/** One card on the map. */
const CardNode = memo(function CardNode({
  id,
  x,
  y,
  radius,
  name,
  label,
  face,
  kind,
  tone,
  picked,
  quiet,
  stop,
}: NodeProps) {
  const glyph = radius * 1.05
  const faced = face !== null && radius >= 9
  return (
    <g
      data-card={id}
      role="button"
      tabIndex={stop ? 0 : -1}
      aria-pressed={picked}
      aria-label={label}
      className="group/node cursor-pointer outline-none"
    >
      <title>{label}</title>
      {/* The ring of the one picked or stood on; and the ground under the
          node, whose fill is a tint the lines would show through. */}
      <circle
        cx={x}
        cy={y}
        r={radius + 4}
        strokeWidth={2}
        className={cn(
          'fill-raise group-focus-visible/node:stroke-accent',
          picked ? 'stroke-accent' : 'stroke-transparent',
        )}
      />
      <circle
        cx={x}
        cy={y}
        r={radius}
        strokeWidth={1.5}
        className={cn(quiet ? 'fill-soft stroke-line' : tone, 'group-hover/node:stroke-[2.5]')}
      />
      {/* Small, a node is told by its colour: a glyph of eight pixels is a
          smudge. */}
      {faced && <NodeFace portrait={face} x={x} y={y} radius={radius} quiet={quiet} />}
      {!faced && glyph >= 9 && (
        <CanonGlyph
          kind={kind}
          x={x - glyph / 2}
          y={y - glyph / 2}
          width={glyph}
          height={glyph}
          className={cn('pointer-events-none', quiet ? 'text-faint' : 'text-text')}
        />
      )}
      {name !== undefined && (
        <text
          x={x}
          y={y + radius + LINE - 2}
          textAnchor="middle"
          strokeWidth={4}
          strokeLinejoin="round"
          className={cn(
            'pointer-events-none stroke-raise text-xs [paint-order:stroke]',
            picked ? 'fill-text font-semibold' : 'fill-dim',
          )}
        >
          {name}
        </text>
      )}
    </g>
  )
})
