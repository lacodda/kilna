import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { BookPlus, History, PackageOpen, Plus, Sparkles, Star } from 'lucide-react'
import type { StyleBrick, StyleOrigin, StyleType } from '@/lib/api/types'
import { picturesAmong } from '@/lib/drop'
import { PACKS } from '@/lib/notices'
import { queries } from '@/lib/query/queries'
import { say } from '@/lib/toast'
import { useProfile, styleTypesOf, say as sayLabel } from '@/lib/useProfile'
import { styleIconOf } from '@/lib/styleIcon'
import { blankStyle, untitledName } from '@/lib/styleDraft'
import { useDebounced } from '@/lib/useDebounced'
import { NEW } from '@/lib/useDraftRow'
import { livingTypes } from '@/lib/styleBrick'
import { answersFacets, packOf } from '@/lib/facets'
import { placesOf, stepIn } from '@/lib/gridKeys'
import { ranked, recentStyles } from '@/lib/styleChoice'
import { MOTION, PICTURE, TEXT, halfOfType, halvesOf } from '@/lib/phrases'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { EmptyState } from '@/components/ui/empty-state'
import { Skeleton, SkeletonGrid } from '@/components/ui/skeleton'
import { Frame, ListDetail } from '@/components/ui/frame'
import { Scroll } from '@/components/Scroll'
import { Loaded } from '@/components/Loaded'
import { pictureIn, readPicture } from '@/lib/pastedPicture'
import { useStar } from '@/features/styles/BrickToggles'
import { useStyleWords } from '@/features/styles/useStyleWords'
import { StyleBrickCard } from '@/features/styles/StyleBrickCard'
import { StyleDropCard } from '@/features/styles/StyleDropCard'
import { StyleEditor } from '@/features/styles/StyleEditor'
import { FacetBox } from '@/features/styles/FacetBox'
import { FromStylesDialog } from '@/features/styles/FromStylesDialog'
import { PacksDialog } from '@/features/styles/PacksDialog'
import { CanonMirror } from '@/features/styles/CanonMirror'
import { NO_SET, SetsPanel } from '@/features/styles/SetsPanel'
import { useExplainPhrases } from '@/features/styles/useExplainPhrases'
import { useNewStyle } from '@/features/styles/useNewStyle'
import { useEntryState, useKeptScroll } from '@/lib/trail'

/*
 * What a type chip is called in its group. "All" is a chip of its own, and the
 * types carry a prefix, so a profile that names a type "all" cannot be taken
 * for it.
 */
const ALL_TYPES = 'all'
const chipOf = (type: string | undefined) => (type === undefined ? ALL_TYPES : `type:${type}`)
const typeOf = (chip: string | undefined) =>
  chip === undefined || chip === ALL_TYPES ? undefined : chip.slice('type:'.length)

const ORIGINS = ['set', 'changed', 'own'] as const satisfies readonly StyleOrigin[]

const STATUSES = ['draft', 'ready', 'dropped'] as const

/** The narrowing the window does itself: the list is small, and read whole. */
interface Narrowing {
  /** A family's key, or `NO_SET` for the styles filed under none. */
  family: string | undefined
  origin: StyleOrigin | undefined
  status: string | undefined
  favorite: boolean
  /** The ones taken last on this machine, by id, when only those are asked. */
  recent: readonly string[] | undefined
  /** What it is found by (v1.0): facets, and the packs styles came in. */
  facets: readonly string[]
}

function narrowed(
  rows: StyleBrick[],
  { family, origin, status, favorite, recent, facets }: Narrowing,
): StyleBrick[] {
  return rows.filter(
    (brick) =>
      (family === undefined ||
        (family === NO_SET ? brick.family === null : brick.family === family)) &&
      (origin === undefined || brick.origin === origin) &&
      (status === undefined || brick.status === status) &&
      (!favorite || brick.favorite === true) &&
      (recent === undefined || recent.includes(brick.id)) &&
      answersFacets(brick, facets),
  )
}

/**
 * The workspace's style dictionary: the parts a picture prompt is built from.
 *
 * One screen for all of them, because the whole point of ADR 0031 is that
 * there is one dictionary and not several: a grid of cards, each led by its
 * pictures, with a dashed card last that makes a new style of whatever is
 * dropped on it. A craft that names no types has none, and the rail does not
 * offer this.
 *
 * **The open style is a panel of the screen, beside the dictionary** - the
 * way an open note is - rather than a dialog over it. The grid narrows to a
 * list's column while one is open, so the cards stay in reach for switching
 * and the style gets the width a paragraph of description and a row of
 * pictures need; a detail column beside a full grid would have left it a
 * third of the window. With none open the grid takes the whole body, as in
 * the mockup. The open style is part of the address, so back walks between
 * styles.
 */
export function StylesView() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { styleId } = useParams()
  const { config } = useProfile()
  const allTypes = styleTypesOf(config)
  // The dictionary in its halves (v0.94): what a picture is built from, and
  // what each composition writes a text out of - the sound of a song.
  const halves = halvesOf(config, allTypes)
  // Kept on the entry of the history (v0.194), as every screen's filters.
  const [halfKey, setHalfKey] = useEntryState<string>('styles.half', PICTURE)

  const [typeKey, setTypeKey] = useEntryState<string | undefined>('styles.type', undefined)
  const [family, setFamily] = useEntryState<string | undefined>('styles.family', undefined)
  const [origin, setOrigin] = useEntryState<StyleOrigin | undefined>('styles.origin', undefined)
  const [status, setStatus] = useEntryState<string | undefined>('styles.status', undefined)
  const [favorite, setFavorite] = useEntryState('styles.favorite', false)
  const [recent, setRecent] = useEntryState('styles.recent', false)
  const [facets, setFacets] = useEntryState<string[]>('styles.facets', [])
  const [text, setText] = useEntryState('styles.text', '')
  const kept = useKeptScroll('styles')
  // Ranked per search, and the canon beside it is a query: not per letter.
  const query = useDebounced(text, 200)
  // A style just made opens with its name ready to be typed over.
  const [fresh, setFresh] = useState<string | null>(null)
  // The page a new style is written on, counted so that a second one starts
  // empty, and the style the first words on it made: the page goes on being
  // the same page when the style gets an address of its own (v0.233).
  const [page, setPage] = useState(0)
  const [made, setMade] = useState<StyleBrick | null>(null)

  const house = useQuery(queries.houseStyles())
  const houseSet = new Set(house.data ?? [])
  const [fromTexts, setFromTexts] = useState(false)
  const [packs, setPacks] = useState(false)
  const [params, setParams] = useSearchParams()
  // Every style, whatever the filters: the search is the window's own
  // (v1.6), by what a style is filed under too, the best answer first - the
  // one its chooser has. The open one is found here, so narrowing the dictionary never closes the style being edited, and a new
  // style's name is kept apart from every other of its type.
  const everything = useQuery(queries.styleBricksMatching(null, ''))
  const counts = useQuery(queries.styleCounts())
  const filed = useStyleWords(allTypes)
  const star = useStar()
  const grid = useRef<HTMLUListElement>(null)

  // The open style's half is the half shown: a link to a phrase opens the
  // sound, a link to an image style the picture.
  const openHalf =
    styleId === undefined
      ? undefined
      : halfOfType(halves, (everything.data ?? []).find((one) => one.id === styleId)?.type_key)
  const half = openHalf ?? halves.find((one) => one.key === halfKey) ?? halves[0]
  const types = half?.types ?? allTypes
  const inHalf = new Set(types.map((one) => one.key))
  // Only the picture's half is made of pictures dropped or pasted on it.
  const pastesPictures = half?.composition == null && half?.key !== TEXT

  const countOf = useMemo(() => new Map(counts.data ?? []), [counts.data])
  const total = (counts.data ?? [])
    .filter(([key]) => inHalf.has(key))
    .reduce((sum, [, n]) => sum + n, 0)

  const open = (id: string | null, replace = false) => {
    void navigate(id === null ? '/styles' : `/styles/${id}`, { replace })
  }

  // A new style is made in the type being looked at, unless that type is
  // retired: then in the first the craft still makes.
  const living = livingTypes(types)
  const current = types.find((one) => one.key === typeKey)
  const makeIn = current !== undefined && living.includes(current) ? current.key : living[0]?.key

  const explainer = useExplainPhrases(half?.composition?.key)

  // What "New style" opens on: a style nobody has written, under a name its
  // type does not have yet.
  const blank =
    makeIn === undefined || everything.data === undefined
      ? undefined
      : blankStyle(
          makeIn,
          untitledName(
            t('styles.untitled'),
            everything.data.filter((one) => one.type_key === makeIn).map((one) => one.name),
          ),
        )

  const make = useNewStyle({
    typeKey: makeIn ?? '',
    bricks: everything.data ?? [],
    onMade: (brick) => {
      // A search would hide what was just made from the dictionary it was
      // made in; the type filter cannot, the style is made in that type.
      setText('')
      setFresh(brick.id)
      open(brick.id)
    },
  })
  const makeMutate = make.mutate

  // One style at a time: a second gesture while the first is being made
  // would reach for the same "Untitled style", which its type already has.
  const making = make.isPending

  const fromFiles = (paths: string[]) => {
    if (making) return
    const { pictures, others } = picturesAmong(paths)
    if (others > 0) say.warn(t('styles.notPictures', { count: others }))
    if (pictures.length > 0) makeMutate({ paths: pictures })
  }

  // A picture pasted while no style is open makes a new one of it - the
  // dashed card's promise. With one open the paste is that style's
  // reference instead (see StyleReferences), so this listens only without.
  useEffect(() => {
    // A phrase is no picture: pasting one makes nothing in the sound.
    if (styleId !== undefined || types.length === 0 || making || pastesPictures === false) return
    const onPaste = (event: ClipboardEvent) => {
      const file = pictureIn(event)
      if (file === undefined) return
      event.preventDefault()
      readPicture(file).then(
        (pasted) => makeMutate({ pasted }),
        (cause: unknown) => say.failed(cause),
      )
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
  }, [styleId, types.length, making, makeMutate, pastesPictures])

  if (types.length === 0) {
    return (
      <Frame>
        <EmptyState
          title={t('styles.noDictionary')}
          body={t('styles.noDictionaryBody')}
          className="flex-1"
        />
      </Frame>
    )
  }

  const retired = current?.retired ?? null
  // The phrases of the half that say nothing of what they mean: asked for
  // at once, every one - the backend explains them in batches (v0.175).
  const unexplained = (everything.data ?? []).filter(
    (brick) =>
      inHalf.has(brick.type_key) &&
      types.find((one) => one.key === brick.type_key)?.form === 'phrase' &&
      brick.description !== null &&
      brick.explanation === null,
  )

  const justMade = made !== null && made.id === styleId ? made : undefined
  const selected =
    styleId === undefined
      ? undefined
      : styleId === NEW
        ? blank
        : ((everything.data ?? []).find((one) => one.id === styleId) ??
          // Made a moment ago, and the lists have yet to hear of it.
          justMade)
  const writing = styleId === NEW || justMade !== undefined
  const filtered =
    typeKey !== undefined ||
    query !== '' ||
    family !== undefined ||
    origin !== undefined ||
    status !== undefined ||
    favorite ||
    recent ||
    facets.length > 0

  const onCardKeys = (event: KeyboardEvent, rows: readonly StyleBrick[]) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const cards = [...(grid.current?.querySelectorAll<HTMLElement>('[data-style-card]') ?? [])]
    const at = cards.indexOf(event.target as HTMLElement)
    const brick = rows[at]
    if (brick === undefined) return
    // By the key's place, not its letter: a Russian layout types "а" there.
    if (event.code === 'KeyF') {
      event.preventDefault()
      star.mutate({ id: brick.id, favorite: brick.favorite !== true })
      return
    }
    const next = stepIn(placesOf(cards), at, event.key)
    if (next === undefined) return
    event.preventDefault()
    cards[next]?.focus()
  }

  const dictionary = (
    <Loaded
      query={everything}
      fill
      skeleton={<SkeletonGrid cells={6} columns={3} cellClassName="h-37.5" />}
    >
      {(all) => {
        const rows = narrowed(
          ranked(
            all.filter(
              (brick) =>
                inHalf.has(brick.type_key) && (typeKey === undefined || brick.type_key === typeKey),
            ),
            query,
            filed,
          ),
          {
            family,
            origin,
            status,
            favorite,
            recent: recent ? recentStyles() : undefined,
            facets,
          },
        )
        return (
          // A hair of room around the grid, so a card's focus ring is not cut
          // by the edge of the scrolling box.
          <Scroll
            label={t('nav.styles')}
            contentClassName="flex flex-col gap-2.5 p-0.5"
            viewportRef={kept}
          >
            {/* The channel's own is not a style: said once, above the
                  dictionary, so nobody goes looking for the mark here. */}
            <p className="text-xs text-faint">{t('styles.brandNote')}</p>
            {current !== undefined && <TypeNote type={current} />}
            {current?.canon_kind != null && <CanonMirror type={current} query={query} />}
            {rows.length === 0 &&
              retired === null &&
              (filtered ? (
                // A search or a type that matched nothing: the way out is the
                // row above, and the dashed card still makes one of this type.
                <EmptyState plain variant="filtered" title={t('styles.noMatches')} />
              ) : (
                <EmptyState plain title={t('styles.empty')} body={t('styles.emptyBody')} />
              ))}
            {/* The arrows walk the cards and F stars one, as in the window a
                style is chosen in; the keys are the cards', not the list's. */}
            <ul
              ref={grid}
              onKeyDown={(event) => onCardKeys(event, rows)}
              className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] items-start gap-2.5"
            >
              {rows.map((brick) => {
                const type = types.find((one) => one.key === brick.type_key)
                return (
                  <StyleBrickCard
                    key={brick.id}
                    brick={brick}
                    type={type}
                    icon={styleIconOf(type)}
                    open={brick.id === styleId}
                    house={houseSet.has(brick.id)}
                    onOpen={() => {
                      setFresh(null)
                      open(brick.id)
                    }}
                  />
                )
              })}
              {/* A retired type makes nothing new: no dashed card under it -
                  nor does a phrase, which is no picture to drop. */}
              {retired === null && half?.composition === null && (
                <StyleDropCard onPaths={fromFiles} busy={making} />
              )}
            </ul>
          </Scroll>
        )
      }}
    </Loaded>
  )

  const detail =
    selected !== undefined ? (
      <StyleEditor
        key={writing ? `${NEW} ${String(page)}` : selected.id}
        brick={selected}
        types={allTypes}
        bricks={everything.data ?? []}
        naming={writing || fresh === selected.id}
        onMade={(brick) => {
          setMade(brick)
          open(brick.id, true)
        }}
        onClose={() => {
          setFresh(null)
          open(null)
        }}
      />
    ) : everything.isPending || everything.isFetching ? (
      // Waiting, not gone: a style just made opens before the list that
      // holds it has come back.
      <Skeleton className="flex-1 rounded-lg" />
    ) : (
      <EmptyState title={t('styles.gone')} body={t('styles.goneBody')} className="flex-1" />
    )

  return (
    <Frame
      head={
        <>
          {/* The halves, when the craft writes texts out of the dictionary
              too: a picture's parts and a song's sound are not one list. */}
          {halves.length > 1 && (
            <SegmentedControl
              aria-label={t('styles.half')}
              value={half?.key ?? PICTURE}
              onValueChange={(next) => {
                setHalfKey(next)
                setTypeKey(undefined)
                setFamily(undefined)
                if (styleId !== undefined) open(null)
              }}
            >
              {halves.map((one) => (
                <Segment key={one.key} value={one.key}>
                  {one.composition !== null
                    ? sayLabel(one.composition.label)
                    : one.key === MOTION
                      ? t('styles.motion')
                      : one.key === TEXT
                        ? t('styles.text')
                        : t('styles.picture')}
                </Segment>
              ))}
            </SegmentedControl>
          )}
          {/* The types as a row of chips, the way the storyboard narrows to a kind
              of shot: "show me every environment" is one click, and the chip that
              is on turns off - letting go of one leaves the group empty, which is
              every type. */}
          <ChipGroup
            aria-label={t('styles.type')}
            value={[chipOf(typeKey)]}
            onValueChange={(next) => {
              setTypeKey(typeOf(next[0]))
              // A family belongs to its type; another type starts unfiled.
              setFamily(undefined)
            }}
          >
            <Chip value={chipOf(undefined)} count={total}>
              {t('styles.allTypes')}
            </Chip>
            {types.map((one) => {
              const Icon = styleIconOf(one)
              const gone = one.retired !== undefined && one.retired !== null
              return (
                <Chip
                  key={one.key}
                  value={chipOf(one.key)}
                  count={countOf.get(one.key) ?? 0}
                  variant={gone ? 'dashed' : undefined}
                  title={gone ? sayLabel(one.retired) : undefined}
                >
                  <Icon aria-hidden className="size-3.5" />
                  {sayLabel(one.label)}
                </Chip>
              )
            })}
          </ChipGroup>
          {/* The second row: the starred, then where a style came from and
              where it stands. The families moved to the panel of sets beside
              the dictionary (v0.132). Each group lets go the way the types
              do - pressing the chip that is on leaves the group empty, which
              is "any". */}
          <div className="flex w-full flex-wrap items-center gap-1.5">
            <ChipGroup
              aria-label={t('styles.favorites')}
              multiple
              value={[...(favorite ? ['favorite'] : []), ...(recent ? ['recent'] : [])]}
              onValueChange={(next) => {
                setFavorite(next.includes('favorite'))
                setRecent(next.includes('recent'))
              }}
            >
              <Chip value="favorite">
                <Star aria-hidden className="size-3.5" />
                {t('styles.favorites')}
              </Chip>
              <Chip value="recent" title={t('styles.recentHint')}>
                <History aria-hidden className="size-3.5" />
                {t('styles.recent')}
              </Chip>
            </ChipGroup>
            {/* By what they are (v1.0): any of the values of an axis, every
                axis asked - and by the pack that brought them. */}
            <FacetBox
              label={t('styles.facets.filter')}
              placeholder={t('styles.facets.filterAdd')}
              value={facets}
              onChange={setFacets}
              packs={packsOf(
                (everything.data ?? []).filter((brick) => inHalf.has(brick.type_key)),
                types,
              )}
              className="min-w-64 flex-1 md:max-w-xl"
            />
            <ChipGroup
              aria-label={t('styles.originLabel')}
              value={origin === undefined ? [] : [origin]}
              onValueChange={(next) => setOrigin(next[0] as StyleOrigin | undefined)}
              className="ml-auto"
            >
              {ORIGINS.map((one) => (
                <Chip key={one} value={one}>
                  {t(`styles.originFilter.${one}`)}
                </Chip>
              ))}
            </ChipGroup>
            <ChipGroup
              aria-label={t('styles.statusLabel')}
              value={status === undefined ? [] : [status]}
              onValueChange={(next) => setStatus(next[0])}
            >
              {STATUSES.map((one) => (
                <Chip key={one} value={one}>
                  {t(`styles.statusFilter.${one}`)}
                </Chip>
              ))}
            </ChipGroup>
          </div>
          <Input
            value={text}
            onChange={(event) => setText(event.target.value)}
            placeholder={t('styles.search')}
            aria-label={t('styles.search')}
            className="max-w-60"
          />
          {/* What adds to the dictionary, in one cluster on the right
              (v0.132): the owner's own phrases read out of their texts
              (v0.94), meanings asked for the phrases that say none, packs,
              and a style from nothing. */}
          <span className="ml-auto flex flex-wrap items-center gap-2">
            {half?.composition != null && (
              <Button variant="soft" onClick={() => setFromTexts(true)}>
                <BookPlus aria-hidden />
                {t('phrases.fromTexts')}
              </Button>
            )}
            {half?.composition != null &&
              unexplained.length > 0 &&
              explainer.label !== undefined && (
                <Button
                  variant="soft"
                  disabled={explainer.pending}
                  onClick={() =>
                    explainer.explain(
                      unexplained.map((brick) => ({
                        phrase: brick.description ?? brick.name,
                        count: 1,
                      })),
                    )
                  }
                >
                  <Sparkles aria-hidden />
                  {t('styles.fillExplanations', { count: unexplained.length })}
                </Button>
              )}
            <Button variant="soft" onClick={() => setPacks(true)}>
              <PackageOpen aria-hidden />
              {t('packs.get')}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setText('')
                setPage(page + 1)
                setMade(null)
                open(NEW)
              }}
              disabled={makeIn === undefined}
            >
              <Plus aria-hidden />
              {t('styles.new')}
            </Button>
          </span>
        </>
      }
    >
      {styleId === undefined ? (
        // The sets beside the whole dictionary; with a style open the list is
        // a column and the panel would leave it no room.
        <div className="flex min-h-0 flex-1 gap-3">
          <SetsPanel
            types={types}
            bricks={(everything.data ?? []).filter((brick) => inHalf.has(brick.type_key))}
            typeKey={typeKey}
            family={family}
            onPick={(type, set) => {
              setTypeKey(type)
              setFamily(set)
            }}
          />
          <div className="flex min-h-0 min-w-0 flex-1 flex-col">{dictionary}</div>
        </div>
      ) : (
        <ListDetail open list={dictionary} detail={detail} />
      )}
      {fromTexts && half?.composition != null && (
        <FromStylesDialog open onOpenChange={setFromTexts} composition={half.composition} />
      )}
      <PacksDialog
        open={packs || params.has(PACKS)}
        onOpenChange={(open) => {
          setPacks(open)
          // The bell opens the packs by the address (v1.12).
          if (!open && params.has(PACKS)) setParams({}, { replace: true })
        }}
      />
    </Frame>
  )
}

/**
 * The packs the styles came in, each called what its set is: a pack files
 * its styles under a family named after it.
 */
function packsOf(bricks: readonly StyleBrick[], types: readonly StyleType[]) {
  const packs = new Map<string, string>()
  for (const brick of bricks) {
    const pack = packOf(brick)
    if (pack === null || packs.has(pack)) continue
    const family = types
      .find((type) => type.key === brick.type_key)
      ?.families?.find((one) => one.key === brick.family)
    packs.set(pack, family === undefined ? pack.slice('pack:'.length) : sayLabel(family.label))
  }
  return [...packs]
    .map(([value, label]) => ({ value, label }))
    .sort((a, b) => a.label.localeCompare(b.label))
}

/**
 * What the dictionary says above a type's bricks, when the craft has something
 * to say: a retired type's bricks are read but no longer made, and a type the
 * canon stands in for is not needed for a hero with a card.
 */
function TypeNote({ type }: { type: StyleType }) {
  const { t } = useTranslation()
  if (type.retired !== undefined && type.retired !== null) {
    return (
      <p className="rounded-lg border border-dashed border-line-2 bg-softer px-4 py-3 text-sm text-dim">
        <span className="font-semibold text-text">
          {t('styles.retiredTitle', { type: sayLabel(type.label) })}
        </span>{' '}
        {sayLabel(type.retired)} {t('styles.retiredBody')}
      </p>
    )
  }
  if (type.canon_kind !== undefined && type.canon_kind !== null) {
    return (
      <p className="rounded-lg border border-dashed border-line-2 bg-softer px-4 py-3 text-sm text-dim">
        {t('styles.canonStandsIn', { type: sayLabel(type.label) })}{' '}
        <Link to="/canon" className="text-accent underline-offset-2 hover:underline">
          {t('styles.openCanon')}
        </Link>
      </p>
    )
  }
  return null
}
