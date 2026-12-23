import { useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ArrowUpRight, ChevronDown, X } from 'lucide-react'
import type { CardSummary, Layer } from '@/lib/api/types'
import { cardKindsOf, LAYERS, type LensChoice } from '@/lib/canon'
import { CanonGlyph } from '@/lib/canonIcon'
import { useLastingState } from '@/lib/lasting'
import { queries } from '@/lib/query/queries'
import { isBoolean } from '@/lib/spaceStore'
import { useEntryState } from '@/lib/trail'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { Input } from '@/components/ui/input'
import { Popover, PopoverPopup, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Skeleton } from '@/components/ui/skeleton'
import { Stage } from '@/components/Stage'
import { CardDetail } from '@/features/canon/CardDetail'
import { GraphMap } from '@/features/canon/GraphMap'
import {
  around,
  degreesOf,
  layout,
  namedLike,
  NO_KIND,
  shownOf,
  tiesOf,
  type Camera,
} from '@/features/canon/map'

/** How far round the open card the map goes: all of it, or one step or two. */
export type Steps = 0 | 1 | 2

/** The address of the map, with a card open beside it and so far round it. */
export function graphAt(id: string | null, steps: Steps = 0): string {
  if (id === null) return '/canon?graph'
  return `/canon?graph=${id}${steps === 0 ? '' : `&steps=${String(steps)}`}`
}

interface Props {
  cards: readonly CardSummary[]
  lens: LensChoice
  /** The card open beside the map, from the address. */
  picked: string | null
  steps: Steps
  /** Pick another card, or go round it; the address changes. */
  onPick: (id: string | null, steps?: Steps) => void
  /** Go into the card. */
  onOpen: (id: string) => void
}

/**
 * The whole canon as a map (v0.143, FR-18 18.4; the whole window, the card
 * beside and the filters since v0.248, ADR 0143): every card a node in its
 * kind's glyph and colour, every relation a line.
 *
 * A press opens the card beside the map, where it is read and written as on
 * its own screen; two go into it, and the way back finds the map as it was
 * left. The map can be narrowed to what stands round the open card, to kinds
 * of card and of relation, and to what may be told to whom; a name typed
 * finds its card.
 */
export function CanonGraph({ cards, lens, picked, steps, onPick, onOpen }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const links = useQuery(queries.canonLinks())
  const kinds = cardKindsOf(config)
  const present = kinds.filter((kind) => cards.some((card) => card.kind === kind))

  // What is left off, rather than what shows: every kind shows until one is
  // let go, whenever the cards arrive. The entry's own (v0.197), as how the
  // map is looked at is: come back to, it is framed as it was left.
  const [hiddenKinds, hideKinds] = useEntryState<string[]>('canon.graph.hidden', [])
  const [hiddenRelations, hideRelations] = useEntryState<string[]>('canon.graph.relations', [])
  const [hiddenLayers, hideLayers] = useEntryState<Layer[]>('canon.graph.layers', [])
  const [needle, setNeedle] = useEntryState('canon.graph.needle', '')
  const [cameras, setCameras] = useEntryState<Record<string, Camera>>('canon.graph.cameras', {})
  const [withLoose, showLoose] = useEntryState('canon.graph.loose', false)
  const [staged, setStaged] = useLastingState('canon.graph.staged', isBoolean, false)

  const all = useMemo(() => links.data ?? [], [links.data])
  const degrees = useMemo(() => degreesOf(tiesOf(all)), [all])
  const shown = useMemo(
    () =>
      shownOf(cards, all, {
        kinds: hiddenKinds,
        relations: hiddenRelations,
        layers: hiddenLayers,
      }),
    [cards, all, hiddenKinds, hiddenRelations, hiddenLayers],
  )
  const card = cards.find((one) => one.id === picked)
  // A card the filters leave out has nothing round it to show.
  const centre = steps > 0 && shown.cards.some((one) => one.id === card?.id) ? card?.id : undefined

  // The whole map is laid out once, with everything on it: a kind let go
  // leaves its places empty rather than moving the rest. What stands round a
  // card is a map of its own, with the card in the middle.
  const whole = useMemo(() => {
    const everything = shownOf(cards, all, { kinds: [], relations: [], layers: [] })
    return layout(
      cards.map((one) => one.id),
      tiesOf(everything.links),
    )
  }, [cards, all])
  const ties = useMemo(() => tiesOf(shown.links), [shown.links])
  const found = useMemo(
    () => (needle.trim() === '' ? null : namedLike(shown.cards, needle)),
    [shown.cards, needle],
  )
  // A card with no relation says nothing on a map of relations, and a canon
  // has dozens: they are counted, and shown when asked for - or when one of
  // them is what was searched for.
  const loose = useMemo(
    () => shown.cards.filter((one) => !degrees.has(one.id)).map((one) => one.id),
    [shown.cards, degrees],
  )
  const asksLoose = loose.some((id) => id === card?.id || found?.includes(id) === true)
  const looseShown = withLoose || asksLoose || loose.length === shown.cards.length
  const drawn = useMemo(() => {
    if (centre === undefined) {
      const left = new Set(looseShown ? [] : loose)
      return { cards: shown.cards.filter((one) => !left.has(one.id)), ties, spots: whole }
    }
    const near = around(ties, centre, steps)
    const own = ties.filter((tie) => near.has(tie.a) && near.has(tie.b))
    return {
      cards: shown.cards.filter((one) => near.has(one.id)),
      ties: own,
      spots: layout([...near.keys()], own, centre),
    }
  }, [shown.cards, ties, centre, steps, whole, loose, looseShown])
  const place = centre === undefined ? 'whole' : `${centre}:${String(steps)}`

  const lit = useMemo(() => (found === null ? null : new Set(found)), [found])
  const next = () => {
    if (found === null || found.length === 0) return
    onPick(found[(found.indexOf(picked ?? '') + 1) % found.length]!)
  }

  const relationKinds = [
    ...(config.relation_kinds ?? []).map((one) => ({ key: one.key, label: sayLabel(one.label) })),
    { key: NO_KIND, label: t('canon.anyRelationKind') },
  ]
    .map((one) => ({
      ...one,
      count: all.filter((link) => (link.kind ?? NO_KIND) === one.key).length,
    }))
    .filter((one) => one.count > 0)
  const narrowed = hiddenRelations.length + hiddenLayers.length

  const head = (
    <div className="flex shrink-0 flex-wrap items-center gap-2">
      <Input
        value={needle}
        onChange={(event) => setNeedle(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter') next()
          if (event.key === 'Escape' && needle !== '') {
            event.preventDefault()
            setNeedle('')
          }
        }}
        placeholder={t('canon.graphSearch')}
        aria-label={t('canon.graphSearch')}
        title={t('canon.graphSearchHint')}
        className="w-44"
      />
      {found !== null && (
        <span role="status" className="text-xs text-faint">
          {t('canon.graphFound', { count: found.length })}
        </span>
      )}
      <ChipGroup
        multiple
        aria-label={t('canon.graphKinds')}
        value={present.filter((kind) => !hiddenKinds.includes(kind))}
        onValueChange={(next) => hideKinds(present.filter((kind) => !next.includes(kind)))}
      >
        {present.map((kind) => {
          const of = config.note_kinds?.find((one) => one.key === kind)
          return (
            <Chip key={kind} value={kind}>
              <CanonGlyph kind={of} className="size-3.5" />
              {of === undefined ? kind : sayLabel(of.label)}
            </Chip>
          )
        })}
      </ChipGroup>
      <Popover>
        <PopoverTrigger
          render={<Button variant={narrowed > 0 ? 'soft' : 'ghost'} size="sm" />}
          title={t('canon.graphFilter')}
        >
          {t('canon.relations')}
          {narrowed > 0 && <span className="font-mono text-2xs">−{narrowed}</span>}
          <ChevronDown aria-hidden />
        </PopoverTrigger>
        <PopoverPopup align="start" className="flex w-72 flex-col gap-2.5 p-3">
          <div className="flex items-center gap-2">
            <PopoverTitle>{t('canon.graphFilter')}</PopoverTitle>
            <Button
              size="xs"
              variant="ghost"
              className="ml-auto"
              disabled={narrowed === 0}
              onClick={() => {
                hideRelations([])
                hideLayers([])
              }}
            >
              {t('canon.graphAll')}
            </Button>
          </div>
          {relationKinds.length > 0 && (
            <ChipGroup
              multiple
              aria-label={t('canon.relationKind')}
              value={relationKinds
                .map((one) => one.key)
                .filter((key) => !hiddenRelations.includes(key))}
              onValueChange={(next) =>
                hideRelations(
                  relationKinds.map((one) => one.key).filter((key) => !next.includes(key)),
                )
              }
            >
              {relationKinds.map((one) => (
                <Chip key={one.key} value={one.key} count={one.count}>
                  {one.label}
                </Chip>
              ))}
            </ChipGroup>
          )}
          <span className="text-2xs text-faint">{t('canon.graphLayers')}</span>
          <ChipGroup
            multiple
            aria-label={t('canon.graphLayers')}
            value={LAYERS.filter((layer) => !hiddenLayers.includes(layer))}
            onValueChange={(next) => hideLayers(LAYERS.filter((layer) => !next.includes(layer)))}
          >
            {LAYERS.map((layer) => (
              <Chip key={layer} value={layer} title={t(`canon.layer.long.${layer}`)}>
                {t(`canon.layer.name.${layer}`)}
              </Chip>
            ))}
          </ChipGroup>
        </PopoverPopup>
      </Popover>
    </div>
  )

  const body = (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2.5">
      {head}
      <div className="@container flex min-h-0 min-w-0 flex-1 gap-2.5">
        <section
          aria-label={t('canon.graph')}
          className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-lg border border-line bg-raise ring-in"
        >
          {links.data === undefined ? (
            <Skeleton className="m-3 flex-1 rounded-lg" />
          ) : drawn.cards.length === 0 ? (
            <EmptyState plain variant="filtered" title={t('canon.noMatches')} className="flex-1" />
          ) : (
            <GraphMap
              // Another map is looked at anew; the same one, where it was.
              key={place}
              cards={drawn.cards}
              ties={drawn.ties}
              spots={drawn.spots}
              degrees={degrees}
              picked={card?.id ?? null}
              found={lit}
              camera={cameras[place] ?? null}
              onCamera={(camera) =>
                setCameras((held) => {
                  const rest = Object.entries(held).filter(([of]) => of !== place)
                  return Object.fromEntries(camera === null ? rest : [...rest, [place, camera]])
                })
              }
              onPick={onPick}
              onOpen={onOpen}
              loose={
                centre !== undefined || loose.length === 0 || loose.length === shown.cards.length
                  ? undefined
                  : { count: loose.length, shown: looseShown, onShow: showLoose }
              }
              staged={staged}
              onStage={setStaged}
            />
          )}
        </section>
        {card !== undefined && (
          <aside
            aria-label={card.title ?? t('canon.untitled')}
            className="flex min-h-0 w-104 shrink-0 flex-col gap-2 @max-[850px]:w-80"
          >
            <div className="flex items-center gap-1">
              <SegmentedControl
                aria-label={t('canon.graphRound')}
                value={String(steps)}
                onValueChange={(next) => onPick(card.id, Number(next) as Steps)}
              >
                <Segment value="0">{t('canon.graphWhole')}</Segment>
                <Segment value="1">{t('canon.graphSteps', { count: 1 })}</Segment>
                <Segment value="2">{t('canon.graphSteps', { count: 2 })}</Segment>
              </SegmentedControl>
              <Button size="sm" className="ml-auto" onClick={() => onOpen(card.id)}>
                {t('canon.openCard')}
                <ArrowUpRight aria-hidden />
              </Button>
              <Button
                variant="icon"
                size="icon-sm"
                aria-label={t('canon.closeCard')}
                title={t('canon.closeCard')}
                onClick={() => onPick(null)}
              >
                <X aria-hidden />
              </Button>
            </div>
            <BesideCard id={card.id} lens={lens} onPick={onPick} />
          </aside>
        )}
      </div>
    </div>
  )

  return staged ? <Stage onClose={() => setStaged(false)}>{body}</Stage> : body
}

/** The card open beside the map: the card itself, as on its own screen. */
function BesideCard({
  id,
  lens,
  onPick,
}: {
  id: string
  lens: LensChoice
  onPick: (id: string | null) => void
}) {
  const { t } = useTranslation()
  const card = useQuery(queries.card(id))
  if (card.isError) {
    return <EmptyState className="flex-1" title={t('canon.gone')} body={t('canon.goneBody')} />
  }
  if (card.data === undefined) return <Skeleton className="flex-1 rounded-lg" />
  return (
    <CardDetail key={id} view={card.data} lens={lens} onOpen={onPick} onGone={() => onPick(null)} />
  )
}
