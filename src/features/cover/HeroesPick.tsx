import { Fragment, useId, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Link } from 'react-router'
import { AlertTriangle, ArrowDown, ArrowUp, ChevronRight, X } from 'lucide-react'
import type {
  CardSummary,
  CoverColumn,
  CoverHero,
  CoverHeroState,
  CoverRow,
  CoverScale,
  CoverSpot,
} from '@/lib/api/types'
import { cardKindOf } from '@/lib/canon'
import { queries } from '@/lib/query/queries'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Popover, PopoverPopup, PopoverTrigger } from '@/components/ui/popover'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Switch } from '@/components/ui/switch'
import { TileButton } from '@/components/ui/tile-button'
import { CardAvatar } from '@/features/canon/CardAvatar'

/** How many heroes a cover names at most: `cover::MOST_HEROES`. */
export const MOST_HEROES = 4

const COLUMNS: readonly CoverColumn[] = ['left', 'centre', 'right']
const ROWS: readonly CoverRow[] = ['top', 'middle', 'bottom']
const SCALES: readonly CoverScale[] = ['same', 'smaller', 'far']

interface Props {
  heroes: CoverHero[]
  /** The chosen cards as the backend read them, in their order: their
   * descriptions, their pictures, where each after the first stands. */
  states: CoverHeroState[]
  disabled?: boolean
  onChange: (heroes: CoverHero[]) => void
}

/**
 * Who the picture is of: the hero the scene describes, or up to four cards
 * of the canon (v0.254, ADR 0149) - each described for a generator from its
 * facts, with its pictures handed over as references. The first stands where
 * the frame says; each after it in its own third, row and size against the
 * first - where it is put, or a third the frame leaves open.
 *
 * A public card is offered first: a cover reads the public layer of the
 * canon and nothing else (`canon::seen_by`). **All layers** shows the inner
 * ones too, each with its layer (v0.133, FR-05 5.3): a hero picked by hand is
 * shown on purpose, and the cover takes its description, its pictures and its
 * bans whatever its layer. The root card - the channel itself - is no hero.
 */
export function HeroesPick({ heroes, states, disabled, onChange }: Props) {
  const { t } = useTranslation()
  const [open, setOpen] = useState(false)
  const cards = useQuery({
    ...queries.cardsMatching({}),
    enabled: open || heroes.length > 0,
  })
  const full = heroes.length >= MOST_HEROES

  const set = (at: number, hero: CoverHero) =>
    onChange(heroes.map((one, index) => (index === at ? hero : one)))
  // Moved first, a hero stands where the frame says, and what kept its own
  // place is not read; the one it changes places with keeps none either -
  // it is given a free third until it is put somewhere.
  const move = (at: number, by: number) => {
    const to = at + by
    if (to < 0 || to >= heroes.length) return
    const next = [...heroes]
    ;[next[at], next[to]] = [next[to]!, next[at]!]
    onChange(next.map((one, index) => (index === 0 ? withoutSpot(one) : one)))
  }

  return (
    <div className="flex flex-col gap-2">
      <SegmentedControl
        aria-label={t('cover.hero.from')}
        value={heroes.length === 0 ? 'scene' : 'card'}
        disabled={disabled}
        onValueChange={(next) => {
          if (next === 'scene') onChange([])
          else setOpen(true)
        }}
      >
        <Segment value="scene">{t('cover.hero.fromScene')}</Segment>
        <Segment value="card">{t('cover.hero.fromCanon')}</Segment>
      </SegmentedControl>

      {heroes.length === 0 ? (
        <span className="text-xs text-faint">{t('cover.hero.sceneHint')}</span>
      ) : (
        <ol aria-label={t('cover.hero.list')} className="flex flex-col gap-2">
          {heroes.map((hero, at) => (
            <HeroRow
              key={hero.card}
              hero={hero}
              state={states.find((one) => one.id === hero.card) ?? null}
              card={(cards.data ?? []).find((one) => one.id === hero.card)}
              at={at}
              count={heroes.length}
              disabled={disabled}
              onChange={(next) => set(at, next)}
              onMove={(by) => move(at, by)}
              onRemove={() =>
                onChange(
                  heroes
                    .filter((_, index) => index !== at)
                    .map((one, index) => (index === 0 ? withoutSpot(one) : one)),
                )
              }
            />
          ))}
        </ol>
      )}

      <CardPicker
        open={open}
        onOpenChange={setOpen}
        cards={cards.data ?? []}
        chosen={heroes.map((hero) => hero.card)}
        disabled={disabled || full}
        label={heroes.length === 0 ? t('cover.hero.pick') : t('cover.hero.add')}
        onPick={(card) => {
          onChange([...heroes, { card, references: true }])
          setOpen(false)
        }}
      />
      {full && (
        <span className="text-xs text-faint">{t('cover.hero.most', { most: MOST_HEROES })}</span>
      )}
    </div>
  )
}

/** A hero with no place of its own: the first, which the frame places. */
function withoutSpot(hero: CoverHero): CoverHero {
  const kept = { ...hero }
  delete kept.spot
  return kept
}

function HeroRow({
  hero,
  state,
  card,
  at,
  count,
  disabled,
  onChange,
  onMove,
  onRemove,
}: {
  hero: CoverHero
  state: CoverHeroState | null
  card: CardSummary | undefined
  at: number
  count: number
  disabled?: boolean
  onChange: (hero: CoverHero) => void
  onMove: (by: number) => void
  onRemove: () => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const title = state?.title ?? card?.title ?? t('cover.hero.gone')

  return (
    <li aria-label={title} className="flex flex-col gap-1.5">
      <div className="flex items-center gap-1">
        {/* The card is where the hero is described and pictured: pressed, it
          opens there, and back comes to the cover (v0.247). */}
        <TileButton
          render={card === undefined ? <div /> : <Link to={`/canon/${card.id}`} />}
          title={card === undefined ? undefined : t('cover.hero.openCard')}
          className={cn(
            'min-w-0 flex-1 flex-row items-center gap-2.5 rounded-lg bg-raise p-1.5',
            card === undefined && 'cursor-default',
          )}
        >
          <CardAvatar title={card?.title ?? state?.title} portrait={card?.portrait ?? null} />
          <span className="flex min-w-0 flex-1 flex-col">
            <b className="truncate text-sm font-semibold">{title}</b>
            <span className="truncate text-xs text-faint">
              {count > 1 && at === 0
                ? t('cover.hero.first')
                : card === undefined
                  ? null
                  : `${sayLabel(cardKindOf(config, card.kind)?.label ?? card.kind)}${
                      card.work_title !== null ? ` · ${card.work_title}` : ''
                    }`}
            </span>
          </span>
          {card !== undefined && (
            <ChevronRight aria-hidden className="size-4 shrink-0 text-faint" />
          )}
        </TileButton>
        {count > 1 && (
          <>
            <Button
              variant="icon"
              size="icon-xs"
              disabled={disabled || at === 0}
              aria-label={t('cover.hero.up', { title })}
              title={at === 1 ? t('cover.hero.makeFirst') : t('cover.hero.upHint')}
              onClick={() => onMove(-1)}
            >
              <ArrowUp />
            </Button>
            <Button
              variant="icon"
              size="icon-xs"
              disabled={disabled || at === count - 1}
              aria-label={t('cover.hero.down', { title })}
              title={t('cover.hero.downHint')}
              onClick={() => onMove(1)}
            >
              <ArrowDown />
            </Button>
          </>
        )}
        <Button
          variant="icon"
          size="icon-xs"
          disabled={disabled}
          aria-label={t('cover.hero.remove', { title })}
          title={t('cover.hero.removeHint')}
          onClick={onRemove}
        >
          <X />
        </Button>
      </div>

      {at > 0 && (
        <SpotPick
          title={title}
          own={hero.spot ?? null}
          shown={state?.spot ?? null}
          disabled={disabled}
          onChange={(spot) => onChange(spot === null ? withoutSpot(hero) : { ...hero, spot })}
        />
      )}

      {state !== null &&
        (state.description === null ? (
          <p className="flex items-start gap-1.5 text-xs text-warn">
            <AlertTriangle aria-hidden className="mt-0.5 size-3.5 shrink-0" />
            {t('cover.hero.undescribed')}
          </p>
        ) : (
          <p className="rounded-md border border-line bg-soft px-2.5 py-2 font-mono text-xs leading-relaxed text-dim">
            {state.description}
          </p>
        ))}
      {state !== null && (
        <Checkbox
          checked={hero.references && state.pictures.length > 0}
          disabled={disabled || state.pictures.length === 0}
          onCheckedChange={(references) => onChange({ ...hero, references })}
        >
          {state.pictures.length === 0
            ? t('cover.hero.noPictures')
            : t('cover.hero.references', { count: state.pictures.length })}
        </Checkbox>
      )}
    </li>
  )
}

/**
 * Where a hero after the first stands: its third, its row and its size
 * against the first. Until one of them is changed it stands where kilna put
 * it - a third the frame leaves open - and says so; changed, the place is the
 * hero's own, and **Let kilna place** gives it back.
 */
function SpotPick({
  title,
  own,
  shown,
  disabled,
  onChange,
}: {
  title: string
  own: CoverSpot | null
  /** Where it stands as the backend read it: its own, or the free one. */
  shown: CoverSpot | null
  disabled?: boolean
  onChange: (spot: CoverSpot | null) => void
}) {
  const { t } = useTranslation()
  const spot: CoverSpot = own ?? shown ?? { column: 'left', row: 'middle', scale: 'smaller' }
  const put = (part: Partial<CoverSpot>) => onChange({ ...spot, ...part })
  const id = useId()

  const parts = [
    {
      key: 'column',
      label: t('cover.hero.column'),
      value: spot.column,
      options: COLUMNS.map((one) => [one, t(`cover.hero.columns.${one}`)] as const),
      pick: (value: string) => put({ column: value as CoverColumn }),
    },
    {
      key: 'row',
      label: t('cover.hero.row'),
      value: spot.row,
      options: ROWS.map((one) => [one, t(`cover.hero.rows.${one}`)] as const),
      pick: (value: string) => put({ row: value as CoverRow }),
    },
    {
      key: 'scale',
      label: t('cover.hero.scale'),
      value: spot.scale,
      options: SCALES.map((one) => [one, t(`cover.hero.scales.${one}`)] as const),
      pick: (value: string) => put({ scale: value as CoverScale }),
    },
  ]

  return (
    <div
      role="group"
      aria-label={t('cover.hero.spot', { title })}
      className="grid grid-cols-[auto_1fr] items-center gap-x-2 gap-y-1 text-xs"
    >
      {parts.map((part) => (
        <Fragment key={part.key}>
          <span id={`${id}-${part.key}`} className="text-faint">
            {part.label}
          </span>
          <SegmentedControl
            aria-labelledby={`${id}-${part.key}`}
            value={part.value}
            disabled={disabled}
            onValueChange={part.pick}
          >
            {part.options.map(([value, words]) => (
              <Segment key={value} value={value}>
                {words}
              </Segment>
            ))}
          </SegmentedControl>
        </Fragment>
      ))}
      <span className="col-span-2">
        {own === null ? (
          <span className="text-faint">{t('cover.hero.placedByKilna')}</span>
        ) : (
          <Button size="xs" variant="ghost" disabled={disabled} onClick={() => onChange(null)}>
            {t('cover.hero.letKilnaPlace')}
          </Button>
        )}
      </span>
    </div>
  )
}

function CardPicker({
  open,
  onOpenChange,
  cards,
  chosen,
  disabled,
  label,
  onPick,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  cards: CardSummary[]
  chosen: string[]
  disabled?: boolean
  label: string
  onPick: (card: string) => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const [text, setText] = useState('')
  const [everyLayer, setEveryLayer] = useState(false)
  const needle = text.trim().toLowerCase()
  const offered = cards.filter(
    (card) =>
      !chosen.includes(card.id) &&
      (everyLayer || card.layer === 'public') &&
      cardKindOf(config, card.kind)?.root !== true &&
      // A competing channel is read, never drawn (v0.147).
      cardKindOf(config, card.kind)?.pictureless !== true &&
      (needle === '' ||
        `${card.title ?? ''} ${card.aliases.join(' ')}`.toLowerCase().includes(needle)),
  )

  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger render={<Button size="xs" className="self-start" disabled={disabled} />}>
        {label}
      </PopoverTrigger>
      <PopoverPopup arrow={false} align="start" className="flex w-80 flex-col gap-2 p-2">
        <Input
          value={text}
          autoFocus
          placeholder={t('cover.hero.search')}
          aria-label={t('cover.hero.search')}
          onChange={(event) => setText(event.target.value)}
        />
        <Switch checked={everyLayer} onCheckedChange={setEveryLayer}>
          {t('cover.hero.everyLayer')}
        </Switch>
        <ul
          aria-label={t('cover.hero.cards')}
          className="flex max-h-80 flex-col gap-0.5 overflow-y-auto"
        >
          {offered.length === 0 && (
            <li className="px-2 py-3 text-sm text-faint">{t('cover.hero.nothing')}</li>
          )}
          {offered.map((card) => (
            <li key={card.id}>
              <Button
                variant="icon"
                size={null}
                onClick={() => onPick(card.id)}
                className="w-full justify-start gap-2 px-1.5 py-1 text-left font-normal"
              >
                <CardAvatar title={card.title} portrait={card.portrait} size="sm" />
                <span className="min-w-0 flex-1 truncate text-sm text-text">
                  {card.title ?? t('cover.hero.untitled')}
                </span>
                <span className="shrink-0 text-2xs text-dim">
                  {sayLabel(cardKindOf(config, card.kind)?.label ?? card.kind)}
                </span>
                {card.layer !== 'public' && (
                  <Badge variant="soft" title={t(`canon.layer.long.${card.layer}`)}>
                    {t(`canon.layer.short.${card.layer}`)}
                  </Badge>
                )}
              </Button>
            </li>
          ))}
        </ul>
      </PopoverPopup>
    </Popover>
  )
}
