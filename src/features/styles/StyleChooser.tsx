import {
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import { Link } from 'react-router'
import { useTranslation } from 'react-i18next'
import { Search, Star, X } from 'lucide-react'
import type { StyleBrick, StyleType } from '@/lib/api/types'
import { AXES, answersFacets, facetKey } from '@/lib/facets'
import { placesOf, stepIn } from '@/lib/gridKeys'
import { byOffer, styleName } from '@/lib/styleBrick'
import {
  facetCounts,
  keepRecent,
  onShelf,
  ranked,
  recentStyles,
  shelvesOf,
  type Shelf,
  type ShelfRow,
} from '@/lib/styleChoice'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Scroll } from '@/components/Scroll'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import {
  Dialog,
  DialogClose,
  DialogDescription,
  DialogPopup,
  DialogTitle,
} from '@/components/ui/dialog'
import { EmptyState } from '@/components/ui/empty-state'
import { Input } from '@/components/ui/input'
import { Kbd } from '@/components/ui/kbd'
import { TileButton } from '@/components/ui/tile-button'
import { StarToggle, useStar } from '@/features/styles/BrickToggles'
import { BrickFace } from '@/features/styles/StyleBrickCard'
import { useStyleWords } from '@/features/styles/useStyleWords'

/** How many values of an axis are offered before "more". */
const FEW = 6

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** What the place is called: "Typography", "Light". */
  label: string
  /** The publication it is chosen for: named under the heading, and the
   *  words the samples are written in. */
  title?: string
  /** The styles the place takes, whatever they are filed under. */
  bricks: readonly StyleBrick[]
  /** Their types. */
  types: readonly StyleType[]
  /** The style in the place. */
  chosen: string | null
  /** The channel's house styles, offered first. */
  house: readonly string[]
  onPick: (brickId: string) => void
}

/**
 * The window a style is chosen in, whatever it is a style of (v1.6): where to
 * look on the left, the facets and a grid of live samples in the middle, and
 * the style the grid stands on told whole on the right.
 *
 * It took the place of a list in a popover, which showed forty pixels of a
 * style and six of them at once; with the packs a place is offered hundreds.
 * A click stands on a style; "Choose", Enter or a click on the one stood on
 * takes it:
 * the description beside the grid is what one is chosen by.
 */
export function StyleChooser({ open, onOpenChange, label, title, ...rest }: Props) {
  const { t } = useTranslation()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup className="h-[min(50rem,calc(100dvh-2rem))] w-[min(75rem,calc(100vw-2rem))]">
        {/* Mounted while open: each opening starts where the place stands. */}
        <Choosing
          {...rest}
          title={title}
          label={label}
          heading={
            <div className="flex min-w-0 shrink-0 flex-col">
              <DialogTitle>{label}</DialogTitle>
              {title !== undefined && title !== '' && (
                <DialogDescription className="mt-0 max-w-60 truncate text-xs">
                  {t('styles.chooser.for', { title })}
                </DialogDescription>
              )}
            </div>
          }
          onPick={(id) => {
            // It leaves on screen: a double click takes a style once.
            if (!open) return
            keepRecent(id)
            rest.onPick(id)
            onOpenChange(false)
          }}
        />
      </DialogPopup>
    </Dialog>
  )
}

function Choosing({
  label,
  title,
  bricks,
  types,
  chosen,
  house,
  heading,
  onPick,
}: Omit<Props, 'open' | 'onOpenChange'> & { heading: ReactNode }) {
  const { t } = useTranslation()
  const filed = useStyleWords(types)
  const [text, setText] = useState('')
  const search = useDeferredValue(text)
  const [shelf, setShelf] = useState<Shelf>('all')
  const [facets, setFacets] = useState<string[]>([])
  const [at, setAt] = useState<string | null>(chosen)
  const grid = useRef<HTMLUListElement>(null)
  const box = useRef<HTMLInputElement>(null)

  // Read once: what was taken last does not change while one is chosen, and
  // the starred are lifted as they stood, so a star set in place leaves its
  // card where it is.
  const [recent] = useState(() => recentStyles())
  const [starred] = useState(
    () => new Set(bricks.filter((one) => one.favorite === true).map((one) => one.id)),
  )
  const houseSet = useMemo(() => new Set(house), [house])
  const needs = { types, house: houseSet, recent }

  const lifted = byOffer(houseSet)
  const offered = [...bricks].sort((a, b) =>
    lifted({ ...a, favorite: starred.has(a.id) }, { ...b, favorite: starred.has(b.id) }),
  )
  const found = ranked(offered, search, filed)
  const shelved = found.filter(
    (one) => onShelf(one, shelf, needs) || (shelf === 'favorite' && starred.has(one.id)),
  )
  if (shelf === 'recent') shelved.sort((a, b) => recent.indexOf(a.id) - recent.indexOf(b.id))
  const shown = shelved.filter((one) => answersFacets(one, facets))
  // The style stood on, and the best of what is shown once it is narrowed
  // away: Enter in the search takes what the search found.
  const current = shown.find((one) => one.id === at) ?? shown[0]

  const cards = () => [...(grid.current?.querySelectorAll<HTMLElement>('[data-style-card]') ?? [])]
  const standOn = (index: number) => {
    const id = shown[index]?.id
    if (id === undefined) return
    setAt(id)
    const card = cards()[index]
    card?.focus()
    card?.scrollIntoView({ block: 'nearest' })
  }

  // The grid opens on the style that is in the place, wherever it stands.
  useEffect(() => {
    const frame = window.requestAnimationFrame(() =>
      grid.current?.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'center' }),
    )
    return () => window.cancelAnimationFrame(frame)
  }, [])

  const star = useStar()
  const onKeys = (event: KeyboardEvent<HTMLElement>) => {
    const command = event.ctrlKey || event.metaKey
    // By the key's place, not its letter: a Russian layout types "а" there.
    if (event.code === 'KeyF' && command) {
      event.preventDefault()
      event.stopPropagation()
      box.current?.focus()
      box.current?.select()
      return
    }
    const target = event.target as HTMLElement
    const inBox = target === box.current
    const onCard = target.closest('[data-style-card]') !== null
    if (event.key === 'Enter' && (inBox || onCard) && current !== undefined) {
      event.preventDefault()
      onPick(current.id)
      return
    }
    const index = current === undefined ? -1 : shown.indexOf(current)
    if (inBox) {
      if (event.key === 'ArrowDown' && index !== -1) {
        event.preventDefault()
        standOn(index)
      }
      return
    }
    if (!onCard || command || event.altKey) return
    if (event.code === 'KeyF' && current !== undefined) {
      event.preventDefault()
      star.mutate({ id: current.id, favorite: current.favorite !== true })
      return
    }
    // From the card the key was pressed on: a held arrow outruns the drawing.
    const all = cards()
    const here = all.findIndex((card) => card.contains(target))
    const next = stepIn(placesOf(all), here, event.key)
    if (next === undefined) return
    event.preventDefault()
    // Up from the first row goes back to the search it was come from.
    if (event.key === 'ArrowUp' && next === here) box.current?.focus()
    else standOn(next)
  }

  return (
    // The keys of the grid and the search, listened to once around both.
    <div role="presentation" className="flex min-h-0 flex-1 flex-col" onKeyDown={onKeys}>
      <div className="flex shrink-0 flex-wrap items-center gap-3 border-b border-line px-4 py-3">
        {heading}
        <div className="relative min-w-52 flex-1">
          <Search
            aria-hidden
            className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-faint"
          />
          <Input
            ref={box}
            autoFocus
            value={text}
            className="pl-8"
            placeholder={t('styles.chooser.search')}
            aria-label={t('styles.chooser.search')}
            onChange={(event) => {
              setText(event.target.value)
              // What is typed looks for the best answer, not for the last
              // style stood on.
              setAt(event.target.value === '' ? chosen : null)
            }}
          />
        </div>
        <span role="status" className="text-sm text-dim tabular-nums">
          {t('styles.chooser.found', { shown: shown.length, all: bricks.length })}
        </span>
        <DialogClose
          render={<Button variant="icon" size="icon-sm" aria-label={t('dialog.close')} />}
        >
          <X aria-hidden />
        </DialogClose>
      </div>

      <div className="flex min-h-0 flex-1">
        <Shelves bricks={bricks} needs={needs} shelf={shelf} onShelf={setShelf} />
        <div className="flex min-w-0 flex-1 flex-col">
          <FacetRows bricks={shelved} value={facets} onChange={setFacets} />
          <Scroll label={label} contentClassName="p-3.5 pt-2.5">
            {shown.length === 0 && (
              <EmptyState
                plain
                variant="filtered"
                title={bricks.length === 0 ? t('cover.brick.nothing') : t('styles.chooser.none')}
                body={bricks.length === 0 ? undefined : t('styles.chooser.noneBody')}
              />
            )}
            <ul
              ref={grid}
              aria-label={label}
              className="grid grid-cols-[repeat(auto-fill,minmax(12.5rem,1fr))] gap-2.5"
            >
              {shown.map((brick) => (
                <Card
                  key={brick.id}
                  brick={brick}
                  type={types.find((one) => one.key === brick.type_key)}
                  title={title}
                  house={houseSet.has(brick.id)}
                  on={brick.id === current?.id}
                  onStand={() => setAt(brick.id)}
                  onPick={() => onPick(brick.id)}
                />
              ))}
            </ul>
          </Scroll>
        </div>
        {current !== undefined && (
          <Told
            brick={current}
            type={types.find((one) => one.key === current.type_key)}
            title={title}
            house={houseSet.has(current.id)}
            onPick={() => onPick(current.id)}
          />
        )}
      </div>

      <div className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-t border-line px-4 py-2 text-xs text-faint">
        <span>{t('styles.chooser.keys.arrows')}</span>
        <Hint keys="Enter">{t('styles.chooser.keys.pick')}</Hint>
        <Hint keys="F">{t('styles.chooser.keys.star')}</Hint>
        <Hint keys="Mod+F">{t('styles.chooser.keys.search')}</Hint>
        <Hint keys="Escape">{t('styles.chooser.keys.close')}</Hint>
      </div>
    </div>
  )
}

function Hint({ keys, children }: { keys: string; children: ReactNode }) {
  return (
    <span className="flex items-center gap-1.5">
      <Kbd keys={keys} />
      {children}
    </span>
  )
}

/** Where to look: the quick lists, the packs, the families. */
function Shelves({
  bricks,
  needs,
  shelf,
  onShelf: onChange,
}: {
  bricks: readonly StyleBrick[]
  needs: Parameters<typeof onShelf>[2]
  shelf: Shelf
  onShelf: (next: Shelf) => void
}) {
  const { t } = useTranslation()
  const quick = (['all', 'favorite', 'recent', 'house'] as const)
    .map((one) => ({
      shelf: one,
      label: t(`styles.chooser.shelf.${one}`),
      count: bricks.filter((brick) => onShelf(brick, one, needs)).length,
    }))
    // An empty list is no place to look; "all" and the open one stay.
    .filter((one) => one.count > 0 || one.shelf === 'all' || one.shelf === shelf)
  const { packs, families } = shelvesOf(bricks, needs.types, {
    starter: t('styles.chooser.starter'),
    mine: t('styles.chooser.mine'),
  })

  const row = (one: ShelfRow) => (
    <li key={one.shelf}>
      <Button
        variant="icon"
        size={null}
        aria-pressed={one.shelf === shelf}
        onClick={() => onChange(one.shelf === shelf ? 'all' : one.shelf)}
        className={cn(
          'w-full justify-start gap-1.5 px-2 py-1 text-left text-sm font-normal text-text',
          one.shelf === shelf && 'bg-accent-soft',
        )}
      >
        {one.shelf === 'favorite' && <Star aria-hidden className="size-3.5 shrink-0 text-warn" />}
        <span className="min-w-0 flex-1 truncate" title={one.label}>
          {one.label}
        </span>
        <span className="text-xs text-faint tabular-nums">{one.count}</span>
      </Button>
    </li>
  )

  return (
    <nav
      aria-label={t('styles.chooser.where')}
      className="hidden w-53 shrink-0 flex-col border-r border-line md:flex"
    >
      <Scroll label={t('styles.chooser.where')} contentClassName="flex flex-col p-2">
        <ul>{quick.map(row)}</ul>
        {packs.length > 1 && (
          <>
            <span className="caption px-2 pt-3 pb-1">{t('styles.chooser.packs')}</span>
            <ul aria-label={t('styles.chooser.packs')}>{packs.map(row)}</ul>
          </>
        )}
        {families.length > 1 && (
          <>
            <span className="caption px-2 pt-3 pb-1">{t('styles.chooser.families')}</span>
            <ul aria-label={t('styles.chooser.families')}>{families.map(row)}</ul>
          </>
        )}
      </Scroll>
    </nav>
  )
}

/**
 * The facets the styles on the shelf hold, a row to an axis: the values most
 * of them hold, in the vocabulary's order, and the rest behind "more". An
 * axis that would not part them has no row.
 */
function FacetRows({
  bricks,
  value,
  onChange,
}: {
  bricks: readonly StyleBrick[]
  value: string[]
  onChange: (next: string[]) => void
}) {
  const { t } = useTranslation()
  const [whole, setWhole] = useState<string[]>([])
  const counts = facetCounts(bricks)
  const rows = AXES.map(({ axis, values }) => {
    const held = values
      .map((one) => `${axis}:${one}`)
      .filter((facet) => counts.has(facet) || value.includes(facet))
    const first = new Set(
      [...held]
        .sort(
          (a, b) =>
            Number(value.includes(b)) - Number(value.includes(a)) ||
            (counts.get(b) ?? 0) - (counts.get(a) ?? 0),
        )
        .slice(0, FEW),
    )
    return { axis, held, few: held.filter((facet) => first.has(facet)) }
  }).filter(({ held }) => held.length > 1 || held.some((facet) => value.includes(facet)))
  if (rows.length === 0) return null

  return (
    <div className="flex max-h-48 shrink-0 flex-col gap-1.5 overflow-y-auto px-3.5 pt-2.5 pb-1">
      {rows.map(({ axis, held, few }) => {
        const all = whole.includes(axis)
        const name = t(`styles.facets.axis.${axis}`)
        return (
          <div key={axis} className="flex items-start gap-2">
            <span className="w-18 shrink-0 pt-1 text-xs text-faint">{name}</span>
            <ChipGroup
              multiple
              aria-label={name}
              value={value.filter((facet) => facet.startsWith(`${axis}:`))}
              onValueChange={(next) =>
                onChange([...value.filter((facet) => !facet.startsWith(`${axis}:`)), ...next])
              }
              className="min-w-0 flex-1"
            >
              {(all ? held : few).map((facet) => (
                <Chip key={facet} value={facet}>
                  {t(`styles.facets.values.${facetKey(facet)}`)}
                </Chip>
              ))}
              {held.length > few.length && (
                <Button
                  variant="link"
                  className="text-xs"
                  aria-expanded={all}
                  onClick={() =>
                    setWhole(all ? whole.filter((one) => one !== axis) : [...whole, axis])
                  }
                >
                  {all
                    ? t('styles.chooser.fewer')
                    : t('styles.chooser.more', { count: held.length - few.length })}
                </Button>
              )}
            </ChipGroup>
          </div>
        )
      })}
    </div>
  )
}

function Card({
  brick,
  type,
  title,
  house,
  on,
  onStand,
  onPick,
}: {
  brick: StyleBrick
  type: StyleType | undefined
  title: string | undefined
  house: boolean
  on: boolean
  onStand: () => void
  onPick: () => void
}) {
  const { t } = useTranslation()
  return (
    // Drawn when it comes into view: a place is offered hundreds, and every
    // lettering among them brings a typeface of its own.
    <li className="relative flex [contain-intrinsic-size:auto_8.5rem] [content-visibility:auto]">
      <TileButton
        data-style-card
        selected={on}
        aria-pressed={on}
        // One stop for the whole grid: Tab goes past it, the arrows go in it.
        tabIndex={on ? 0 : -1}
        onClick={on ? onPick : onStand}
        className="w-full rounded-lg bg-raise"
      >
        <BrickFace brick={brick} type={type} title={title} />
        <span className="flex min-w-0 flex-col gap-0.5 px-2.5 pt-2 pb-2">
          <span className="flex min-w-0 items-center gap-1.5 pr-6">
            <b className="min-w-0 flex-1 truncate text-sm font-semibold">{styleName(brick)}</b>
            {house && <Chip variant="accent">{t('cover.brick.house')}</Chip>}
          </span>
          <span className="truncate text-xs text-dim">
            {brick.when_to_use ?? brick.description ?? ''}
          </span>
        </span>
      </TileButton>
      <StarToggle brick={brick} tabIndex={-1} className="absolute top-19.5 right-1" />
    </li>
  )
}

/** The style the grid stands on, told whole. */
function Told({
  brick,
  type,
  title,
  house,
  onPick,
}: {
  brick: StyleBrick
  type: StyleType | undefined
  title: string | undefined
  house: boolean
  onPick: () => void
}) {
  const { t } = useTranslation()
  const family = type?.families?.find((one) => one.key === brick.family)
  const filed = [
    ...(type === undefined ? [] : [sayLabel(type.label)]),
    ...(family === undefined ? [] : [sayLabel(family.label)]),
    ...(house ? [t('styles.chooser.channel')] : []),
  ]
  return (
    <aside
      aria-label={t('styles.chooser.told')}
      className="hidden w-75 shrink-0 flex-col border-l border-line lg:flex"
    >
      <Scroll label={styleName(brick)} contentClassName="flex flex-col gap-2.5 p-3.5">
        <BrickFace
          brick={brick}
          type={type}
          title={title}
          className="h-32.5 overflow-hidden rounded-lg border border-line"
        />
        <span className="flex items-center gap-2">
          <b className="min-w-0 flex-1 text-base font-semibold">{styleName(brick)}</b>
          <StarToggle brick={brick} />
        </span>
        <span className="text-xs text-dim">{filed.join(' · ')}</span>
        {brick.explanation !== null && <p className="text-sm">{sayLabel(brick.explanation)}</p>}
        {brick.description !== null && <p className="text-sm">{brick.description}</p>}
        {brick.when_to_use !== null && (
          <>
            <span className="caption mt-1">{t('styles.chooser.when')}</span>
            <p className="text-sm text-dim">{brick.when_to_use}</p>
          </>
        )}
        {(brick.facets ?? []).length > 0 && (
          <span className="flex flex-wrap gap-1">
            {(brick.facets ?? []).map((facet) => (
              <Chip key={facet} variant="soft">
                {t(`styles.facets.values.${facetKey(facet)}`)}
              </Chip>
            ))}
          </span>
        )}
      </Scroll>
      <div className="flex shrink-0 flex-wrap gap-2 border-t border-line p-3.5">
        <Button variant="primary" onClick={onPick}>
          {t('cover.brick.choose')}
        </Button>
        <Button render={<Link to={`/styles/${brick.id}`} />}>{t('styles.chooser.open')}</Button>
      </div>
    </aside>
  )
}
