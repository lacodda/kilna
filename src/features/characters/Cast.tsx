import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Star } from 'lucide-react'
import type { Character } from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Tile, TileAction, TileButton } from '@/components/ui/tile-button'
import { RowContextMenu, type RowAction } from '@/components/RowMenu'
import { CardAvatar } from '@/features/canon/CardAvatar'
import { CastTable } from '@/features/characters/CastTable'
import { DescriptionMark } from '@/features/characters/DescriptionMark'
import { Portrait } from '@/features/characters/Portrait'

export type CastView = 'gallery' | 'chips' | 'small' | 'table'

export interface CastProps {
  people: readonly Character[]
  /** What the list is called: the group it is of, or all of them. */
  label: string
  view: CastView
  onPress: (one: Character) => void
  /** Those chosen already, where the list is there to choose from. */
  chosen?: readonly string[]
  /** The names of the groups a character is in. */
  groupsOf: (one: Character) => string[]
  /** What the second mouse button offers; none where a press only chooses. */
  actionsOf?: (one: Character) => RowAction[]
  onStar?: (one: Character) => void
  /** Whether a card that is not public says its layer: where what is chosen
   *  is about to be shown. */
  layers?: boolean
}

/**
 * The characters, drawn one of the ways a list of people is looked at (v1.20,
 * ADR 0179): by their faces, as chips of two sizes, or as a table. One drawing
 * for the screen of them, for a cover's choice of its heroes and for the
 * styles, so a face is met the same everywhere. The map of their relations is
 * a drawing of its own (`CastMap`).
 */
export function Cast(props: CastProps) {
  const { people, label, view } = props
  if (view === 'table') return <CastTable {...props} />
  return (
    <ul
      aria-label={label}
      className={cn(
        view === 'gallery'
          ? 'grid grid-cols-[repeat(auto-fill,minmax(9.5rem,1fr))] gap-2.5'
          : view === 'chips'
            ? 'flex flex-wrap gap-2'
            : 'flex flex-wrap gap-1.5',
      )}
    >
      {people.map((one) => (
        <li key={one.card.id} className="flex min-w-0">
          <Person one={one} {...props} view={view} />
        </li>
      ))}
    </ul>
  )
}

function Person({
  one,
  view,
  onPress,
  chosen,
  actionsOf,
  onStar,
  layers = false,
}: CastProps & { one: Character; view: Exclude<CastView, 'table'> }) {
  const { t } = useTranslation()
  const name = one.card.title ?? t('canon.untitled')
  const picked = chosen?.includes(one.card.id) === true
  const layer = layers && one.card.layer !== 'public' && (
    <Badge variant="soft" title={t(`canon.layer.long.${one.card.layer}`)}>
      {t(`canon.layer.short.${one.card.layer}`)}
    </Badge>
  )
  const press = {
    onClick: () => onPress(one),
    selected: picked,
    ...(chosen === undefined ? {} : { 'aria-pressed': picked }),
  }

  const face = (() => {
    if (view === 'small') {
      return (
        <TileButton
          {...press}
          title={one.role ?? undefined}
          className="flex-row items-center gap-1.5 rounded-full bg-transparent py-0.5 pr-2.5 pl-0.5"
        >
          <CardAvatar title={one.card.title} portrait={one.card.portrait} size="sm" round />
          <span className="truncate text-xs">{name}</span>
        </TileButton>
      )
    }
    if (view === 'chips') {
      return (
        <TileButton
          {...press}
          className="max-w-72 flex-row items-center gap-2.5 rounded-xl bg-raise p-1.5 pr-3.5"
        >
          <CardAvatar title={one.card.title} portrait={one.card.portrait} size="lg" round />
          <span className="flex min-w-0 flex-col">
            <b className="truncate text-sm font-semibold">{name}</b>
            {one.role !== null && <span className="truncate text-xs text-dim">{one.role}</span>}
          </span>
          {layer}
          <Waiting one={one} />
        </TileButton>
      )
    }
    return (
      <TileButton {...press} className="w-full flex-1 rounded-xl bg-raise">
        <span className="relative">
          <Portrait one={one} across={260} className="w-full text-5xl" />
          <span className="absolute top-2 right-2 flex">
            <Waiting one={one} said />
          </span>
        </span>
        <span className="flex flex-col gap-0.5 px-2.5 pt-2 pb-2.5">
          <b className="truncate text-sm font-semibold">{name}</b>
          <span className="line-clamp-2 min-h-4 text-xs text-dim" title={one.role ?? undefined}>
            {one.role}
          </span>
          <span className="flex flex-wrap items-center justify-between gap-1">
            <DescriptionMark state={one.description} />
            {layer}
          </span>
        </span>
      </TileButton>
    )
  })()

  const tile: ReactNode =
    onStar === undefined || view !== 'gallery' ? (
      face
    ) : (
      <>
        {face}
        <TileAction
          corner="top-start"
          label={`${t(one.starred ? 'characters.unstar' : 'characters.star')}: ${name}`}
          aria-pressed={one.starred}
          onClick={() => onStar(one)}
          // A star that is on stays in sight; one that is off waits for the
          // pointer, as every action over a picture does.
          className={cn(one.starred && 'text-warn opacity-100')}
        >
          <Star aria-hidden className={cn(one.starred && 'fill-current')} />
        </TileAction>
      </>
    )
  if (actionsOf === undefined) return <Tile className="w-full">{tile}</Tile>
  return (
    <RowContextMenu actions={actionsOf(one)} render={<Tile className="w-full" />}>
      {tile}
    </RowContextMenu>
  )
}

/** How many of the assistant's facts wait on the card to be settled. */
export function Waiting({ one, said = false }: { one: Character; said?: boolean }) {
  const { t } = useTranslation()
  const count = one.card.drafts
  if (count === 0) return null
  return (
    <span
      title={t('characters.waiting', { count })}
      className="shrink-0 rounded-full bg-accent px-1.5 text-2xs font-bold text-on-accent"
    >
      {said ? t('characters.waitingShort', { count }) : count}
    </span>
  )
}
