import type { Place, WorkPlan } from '@/lib/api/types'
import { closingOf } from '@/lib/availability'
import { today as todayOf } from '@/lib/month'
import { dayOfStamp, inPeriod } from '@/lib/period'
import type {
  RepeatLevel,
  ScheduledRelease,
  ScoredWork,
  Vibe,
  VibeAxes,
  WorkMedia,
} from '@/lib/api/types'
import { fromSpace, keepInSpace } from '@/lib/spaceStore'
import { standsAt, stopOf } from '@/lib/stages'
import { resolveVibe } from '@/lib/vibe'

/** A working gap: something started but not carried through. */
export type Gap =
  | 'unscored'
  | 'unscheduled'
  | 'stale'
  | 'notOpen'
  | 'readyForVideo'
  | 'noAudio'
  | 'noCover'
  | 'readyToPublish'

/** The gaps read off a work's media, asked apart from the rows (v0.155). */
export const MEDIA_GAPS: readonly Gap[] = ['readyForVideo', 'noAudio', 'noCover', 'readyToPublish']

/** Every work's media, by id. */
export type MediaOf = Readonly<Record<string, WorkMedia>>

/**
 * A slice by what the guard of repeats says of a work (ADR 0054): `any` for
 * every work that wears a mark, `red` for the ones whose song says a rare
 * word a song out or booked within the window says. The mark was on every
 * row since v0.90 and could only be looked for by eye.
 */
export type RepeatSlice = 'any' | 'red'

/** The slices, in the order they are offered - one list for the chips and for
 * the check on a stored filter, as `GAPS` is. */
export const REPEAT_SLICES: RepeatSlice[] = ['any', 'red']

/** Every work's mark, by work, as far as a slice reads it. */
export type RepeatLevels = ReadonlyMap<string, { level: RepeatLevel }>

function inSlice(level: RepeatLevel | undefined, slice: RepeatSlice): boolean {
  return level !== undefined && (slice === 'any' || level === 'red')
}

/** How many works are in each slice, across the whole catalogue - as the gap
 * chips count, and for the same reason. */
export function countRepeats(
  rows: readonly ScoredWork[],
  repeats: RepeatLevels,
): Record<RepeatSlice, number> {
  const counts: Record<RepeatSlice, number> = { any: 0, red: 0 }
  for (const row of rows) {
    const level = repeats.get(row.work_id)?.level
    for (const slice of REPEAT_SLICES) if (inSlice(level, slice)) counts[slice] += 1
  }
  return counts
}

export interface CatalogueFilter {
  search?: string
  status?: string
  kind?: string
  tier?: string
  /** One of the author's own words, matched whole and case-insensitively. */
  tag?: string
  gap?: Gap
  /** Only the works the guard of repeats marks, or marks red. */
  repeats?: RepeatSlice
  /** Only the starred: works marked to come back to. */
  bookmarked?: true
  /** A stage stop, as its percentage — works standing at exactly that stop.
      The percentage and not the key, because a row carries the number and the
      keys live in the profile: this module stays about rows. */
  stage?: number
  /** A collection, by id: the works it holds. */
  collection?: string
  /** What the work feels like (FR-02), a key on each line: works that show
   *  that mood, that character, that complexity - their own or the one they
   *  take from what they were made from. */
  mood?: string
  character?: string
  complexity?: string
  /** When it went out and when its cover last changed (v0.235): a year, a
   *  month or a day, as `2024-03`. A field of the line rather than a funnel
   *  only, so a saved view can hold "what went out in March". */
  released?: string
  cover?: string
}

/** A column the table can be ordered by. */
export type SortColumn =
  | 'title'
  | 'stage'
  | 'vibe'
  | 'total'
  | 'place'
  | 'compared'
  | 'moved'
  | 'status'
  | 'versions'
  | 'release'
  | 'out'
  | 'cover'
  | 'views'
  | 'created'
  | 'updated'
export type SortDirection = 'asc' | 'desc'

export interface Sort {
  column: SortColumn
  direction: SortDirection
}

/** What the catalogue opens on: the strongest work first, as it always has. */
export const DEFAULT_SORT: Sort = { column: 'total', direction: 'desc' }

/**
 * A work as the catalogue draws it: its row, and the release it is going out
 * with next.
 *
 * The catalogue's own payload knows how many releases a work has booked, not
 * which or when; the calendar's knows each booking, with the readiness the
 * backend judged for it. The two are joined here rather than a second
 * readiness being worked out on the way: the chip in the calendar and the
 * cell in this table then read the same verdict and cannot disagree.
 */
export interface CatalogueRow extends ScoredWork {
  /** The earliest booking that has not gone out yet, or null when nothing is
   * booked. A slot whose day has passed without the release being marked out
   * still counts: it is the booking most in need of an answer. */
  next_release: ScheduledRelease | null
  /** The work's open planned slot (v0.138, FR-11), or null. */
  plan?: WorkPlan | null
  /** The days it went out, the last one first (v0.235): its own releases and
   *  those of what was made from it. Empty for a work that has not. */
  out?: readonly string[]
  /** What of it is out and not open to everyone any more (v0.249): its own
   *  releases and those of what was made from it. */
  closed?: readonly ScheduledRelease[]
  /** Where the answers about pairs put it among its kind (v1.39), once it was
   *  asked about and a column or the sort reads it. */
  place?: Place
}

/** Give every row its place, out of the works that were held side by side. */
export const withPlaces = (
  rows: readonly CatalogueRow[],
  places: ReadonlyMap<string, Place>,
): CatalogueRow[] => rows.map((row) => ({ ...row, place: places.get(row.work_id) }))

/**
 * Give every row its next release, out of the calendar's list.
 *
 * Only what holds a day and has not gone out counts - the same two facts the
 * row's `scheduled` count is made of. A work's releases are compared by day,
 * then by the hour when one is set, so two on the same day resolve the same
 * way on every render. `releases` is absent while the calendar is still being
 * read, and every row then has none rather than waiting for it.
 */
export function withNextReleases(
  rows: readonly ScoredWork[],
  releases: readonly ScheduledRelease[] | undefined,
  /** The open planned slots, each riding with its work (v0.140). */
  plans: readonly WorkPlan[] = [],
): CatalogueRow[] {
  const planned = new Map(plans.map((plan) => [plan.work_id, plan]))
  const next = new Map<string, ScheduledRelease>()
  const went = new Map<string, string[]>()
  const closed = new Map<string, ScheduledRelease[]>()
  for (const release of releases ?? []) {
    const stamp = release.released_at ?? release.scheduled_at
    if (release.status === 'released' && stamp !== null) {
      went.set(release.work_id, [...(went.get(release.work_id) ?? []), dayOfStamp(stamp)])
    }
    if (closingOf(release) !== null) {
      closed.set(release.work_id, [...(closed.get(release.work_id) ?? []), release])
    }
    if (release.scheduled_at === null || release.status === 'released') continue
    const held = next.get(release.work_id)
    if (held === undefined || sooner(release, held)) next.set(release.work_id, release)
  }
  // A song's next release is the soonest of what was made from it: it goes
  // out as its audio, its clip and its shorts (v0.86, ADR 0047), and its row
  // lists them in `publications`.
  return rows.map((row) => {
    let soonest = next.get(row.work_id) ?? null
    const days = new Set(went.get(row.work_id))
    const shut = [...(closed.get(row.work_id) ?? [])]
    for (const made of row.publications ?? []) {
      const theirs = next.get(made)
      if (theirs !== undefined && (soonest === null || sooner(theirs, soonest))) soonest = theirs
      for (const day of went.get(made) ?? []) days.add(day)
      shut.push(...(closed.get(made) ?? []))
    }
    return {
      ...row,
      next_release: soonest,
      plan: planned.get(row.work_id) ?? null,
      out: [...days].sort((a, b) => b.localeCompare(a)),
      closed: shut,
    }
  })
}

/** Whether `a` goes out before `b`. Both hold a day; an hour is only a
 * tiebreak, and a release with none goes first, as the start of its day. */
function sooner(a: ScheduledRelease, b: ScheduledRelease): boolean {
  const day = (a.scheduled_at ?? '').localeCompare(b.scheduled_at ?? '')
  if (day !== 0) return day < 0
  const hour = (a.hour?.time ?? '').localeCompare(b.hour?.time ?? '')
  if (hour !== 0) return hour < 0
  return a.id.localeCompare(b.id) < 0
}

/**
 * Narrow the catalogue in the app rather than in SQL.
 *
 * The fields narrow here: the whole catalogue is one query and a few hundred
 * rows at most, so filtering costs nothing and the unfiltered total stays in
 * hand for a "showing N of M" count.
 *
 * The text does not, and cannot. A row holds a title, not the lyric under it,
 * so "which of my songs mention a fridge" is a question these rows have no way
 * to answer — it is asked of the index and arrives as `matching`, the ids the
 * search found, in the order it ranked them. `undefined` means nothing was
 * typed; an empty list means nothing matched, which is a different answer and
 * must narrow to nothing.
 *
 * The title is still matched here as well, so a half-typed title narrows on the
 * keystroke rather than on the round trip.
 */
export function narrow<Row extends ScoredWork & Partial<CatalogueRow>>(
  rows: Row[],
  filter: CatalogueFilter,
  matching?: readonly string[],
  repeats?: RepeatLevels,
  media?: MediaOf,
): Row[] {
  const needle = filter.search?.trim().toLowerCase() ?? ''
  const found = matching === undefined ? undefined : new Set(matching)

  return rows.filter((row) => {
    if (filter.status !== undefined && row.status !== filter.status) return false
    if (filter.kind !== undefined && row.kind !== filter.kind) return false
    if (filter.tier !== undefined && row.tier !== filter.tier) return false
    // A whole word, not a substring: `tag:win` should not drag in `winter`.
    // Tags are chosen from what the workspace already holds, so the exact word
    // is the one a person means; substring matching would make the narrowest
    // tool in the box the vaguest.
    if (filter.tag !== undefined && !hasTag(row, filter.tag)) return false
    if (filter.gap !== undefined && !hasGap(row, filter.gap, media?.[row.work_id])) return false
    // The marks are read off the guard, not off the row. Until they arrive
    // nothing is known to repeat, and the slice is empty rather than wrong.
    if (
      filter.repeats !== undefined &&
      !inSlice(repeats?.get(row.work_id)?.level, filter.repeats)
    ) {
      return false
    }
    if (filter.bookmarked === true && row.bookmarked_at === null) return false
    if (filter.stage !== undefined && row.stage !== stopOf(filter.stage)) return false
    if (filter.collection !== undefined && row.collection_id !== filter.collection) return false
    for (const line of ['mood', 'character', 'complexity'] as const) {
      if (filter[line] !== undefined && row.vibe?.vibe[line] !== filter[line]) return false
    }
    const { released, cover } = filter
    if (released !== undefined && !(row.out ?? []).some((day) => inPeriod(day, released)))
      return false
    if (cover !== undefined && !coverDays(row).some((day) => inPeriod(day, cover))) return false
    if (needle !== '') {
      // Either way of matching is enough: the index knows the bodies, and the
      // title check keeps a partly typed name narrowing before the search
      // answers. `холодильник` finds the lyric; `холод` finds the title.
      const byTitle = row.title.toLowerCase().includes(needle)
      const byText = found?.has(row.work_id) ?? false
      if (!byTitle && !byText) return false
    }
    return true
  })
}

/** The day a work's cover last changed, as the list a funnel reads. */
export function coverDays(row: Pick<ScoredWork, 'cover_at'>): readonly string[] {
  return row.cover_at === undefined ? [] : [dayOfStamp(row.cover_at)]
}

/** Whether the work carries this tag, ignoring case in any language. */
function hasTag(row: ScoredWork, tag: string): boolean {
  const wanted = tag.toLowerCase()
  return row.tags.some((held) => held.toLowerCase() === wanted)
}

/** The gaps a work can have, in the order they are offered. Exported because
 * the chips above the table and the check on a stored filter must be reading
 * one list - two would agree today and differ after the next gap is added. */
export const GAPS: Gap[] = [
  'unscored',
  'unscheduled',
  'stale',
  'notOpen',
  'readyForVideo',
  'noAudio',
  'noCover',
  'readyToPublish',
]

/**
 * How many works have each gap, across the whole catalogue.
 *
 * Of everything rather than of what is on show, as the kind chips count: a
 * chip reading 0 because another filter hid its works would say the gap is
 * closed when it is only out of sight. The count is what makes the chip
 * worth pressing - "Not scored · 12" is a job, "Not scored" is a label.
 */
export function countGaps(
  rows: readonly ScoredWork[],
  media?: MediaOf,
): Partial<Record<Gap, number>> {
  // The gaps read off a work's media are counted only once the media are
  // known (v0.155): a chip reading 0 before they are looked for would say
  // every work holds its track.
  const counted = media === undefined ? GAPS.filter((gap) => !MEDIA_GAPS.includes(gap)) : GAPS
  const counts: Partial<Record<Gap, number>> = {}
  for (const gap of counted) counts[gap] = 0
  for (const row of rows)
    for (const gap of counted) if (hasGap(row, gap, media?.[row.work_id])) counts[gap]! += 1
  return counts
}

/**
 * Whether a work is missing a step it has already earned.
 *
 * Only what can still be acted on counts. The predecessor's first version of
 * this listed ten works that had already gone out, offering to fix something
 * finished — the rule since: the automation shows what is still open.
 */
function hasGap(
  row: ScoredWork & Pick<CatalogueRow, 'closed'>,
  gap: Gap,
  media: WorkMedia | undefined,
): boolean {
  switch (gap) {
    // Nothing has judged it yet, so nothing can rank it.
    case 'unscored':
      return row.total === null
    // Judged, nothing out, nothing booked — the work that is ready and waiting.
    // A released work is deliberately excluded: it needs nothing.
    case 'unscheduled':
      return row.total !== null && row.released === 0 && row.scheduled === 0
    // The score describes a draft that has since been rewritten.
    case 'stale':
      return row.stale
    // Out, and closed, left by link or deleted since (v0.249): the one slice
    // about what went out, because the songs to open again or to put out anew
    // are found nowhere else.
    case 'notOpen':
      return (row.closed ?? []).length > 0
    // What a batch of a plugin is asked about (v0.155, FR-21 21.3), read off
    // the work's media and only of what has not gone out. Until the media
    // arrive nothing is known to hold anything, and the slice is empty
    // rather than wrong.
    case 'readyForVideo':
      return (
        media !== undefined &&
        row.released === 0 &&
        media.audio &&
        !media.video &&
        (media.cover || !media.wants_cover)
      )
    case 'noAudio':
      return media !== undefined && row.released === 0 && !media.audio
    case 'noCover':
      return media !== undefined && row.released === 0 && media.wants_cover && !media.cover
    // Its video is made (FR-21 21.3: "has the MP4"): what is left is to put
    // it out.
    case 'readyToPublish':
      return media !== undefined && row.released === 0 && media.video
  }
}

/** True when anything is narrowing the list — what an empty result has to
 * explain. The header funnels count too, when they are handed over. */
export function isNarrowed(filter: CatalogueFilter, columns?: ColumnFilters): boolean {
  return (
    (filter.search !== undefined && filter.search.trim() !== '') ||
    filter.status !== undefined ||
    filter.kind !== undefined ||
    filter.tier !== undefined ||
    filter.tag !== undefined ||
    filter.gap !== undefined ||
    filter.repeats !== undefined ||
    filter.bookmarked === true ||
    // Left out when the stage filter arrived, so a catalogue narrowed to one
    // stop showed no count and no "clear" — and an empty result blamed nothing.
    filter.stage !== undefined ||
    filter.collection !== undefined ||
    filter.mood !== undefined ||
    filter.character !== undefined ||
    filter.complexity !== undefined ||
    filter.released !== undefined ||
    filter.cover !== undefined ||
    isNarrowedByColumns(columns)
  )
}

/**
 * What the funnels in the column headers hold.
 *
 * A second filter beside `CatalogueFilter` rather than more fields on it: the
 * query box and the chips write that one as a single line, and a set of
 * ticked stages has no place in the line. The two compose as AND, and both
 * last as long: see `loadFilter`.
 */
export interface ColumnFilters {
  /** Part of the title, matched case-insensitively. */
  title?: string
  /** Status keys: works standing at any of them. The toolbar had a dropdown
   * for one status until v0.79; the funnel on the column asks for several,
   * and `status:` in the box still asks for one. */
  statuses?: string[]
  /** Stage stops, as their percentages: works standing at any of them. What
   * a view saved before v0.119 ticked - a stop of the older scale, the "no
   * stage" entry - is read as the stop it lands on (`stopOf`). */
  stages?: number[]
  /** Tier keys, as the total's letter shows them, and `EMPTY_TICK` for
   *  works with no tier. The total's funnel since v0.140: each tier is a
   *  range of the score, from its `min` to the next one's. */
  tiers?: string[]
  /** Where the next release stands (v0.140): `planned` - a booking or a
   *  planned slot ahead - `overdue` - its day has passed and it is not out -
   *  or `undated`, nothing ahead. */
  booking?: string[]
  /** The months it went out in and the month its cover last changed in
   *  (v0.235), as periods - `2024-03` - and `EMPTY_TICK` for a work that has
   *  not gone out, or has no cover. */
  out?: string[]
  covers?: string[]
  /** Collection ids, and `EMPTY_TICK` for works in none (v0.140). */
  collections?: string[]
  /** The work's tags, and `EMPTY_TICK` for works with none (v0.140). */
  tags?: string[]
  /** Mark keys: works carrying any of them - or, with `EMPTY_TICK`, works
   *  carrying none. */
  marks?: string[]
  /** What the works feel like (FR-02), as ticks: `mood:dark`,
   *  `character:edgy`, `complexity:simple`, and `none` for works nobody has
   *  said anything of. Ticks on one line ask for any of them; ticks on two
   *  lines ask for both; `none` is beside the rest, not against them. */
  vibe?: string[]
  /** How each funnel reads its ticks (v0.139, FR-12 12.2), only where it
   *  is not the plain "with any of them". */
  logic?: Partial<Record<FilterableColumn, ColumnLogic>>
}

/** Whether a funnel keeps the works its ticks match, or drops them. */
export type Polarity = 'include' | 'exclude'
/** Whether a work must match any of the ticks, or every one. */
export type Combine = 'or' | 'and'

/** How a funnel reads its ticks: "with any of them" unless it says else. */
export interface ColumnLogic {
  polarity?: Polarity
  combine?: Combine
}

/** The tick for works with nothing in the column: no mark, no tier. */
export const EMPTY_TICK = '(empty)'

/**
 * The columns a work holds one value of - one status, one stop, one tier.
 * "With all of" two ticks of one would ask a work to stand in two places, so
 * the funnel does not offer it for two ticks or more (`andBlocked`).
 */
const SINGLE_VALUED: ReadonlySet<FilterableColumn> = new Set([
  'statuses',
  'stages',
  'tiers',
  'booking',
  'covers',
  'collections',
])

/**
 * The profile's tiers, highest first, each with its letter and the range of
 * the score it stands for (v0.140): S, A, B, C... by rank, from its `min` up
 * to the next tier's - the letter the total's cell shows, and the ranges its
 * funnel ticks.
 */
export function tierRanges<T extends { key: string; min: number }>(
  tiers: readonly T[],
): { tier: T; letter: string; from: number; below: number | null }[] {
  const ranked = [...tiers].sort((a, b) => b.min - a.min)
  return ranked.map((tier, rank) => ({
    tier,
    letter: TIER_LETTERS[rank] ?? String(rank + 1),
    from: tier.min,
    below: rank === 0 ? null : (ranked[rank - 1]?.min ?? null),
  }))
}

const TIER_LETTERS = ['S', 'A', 'B', 'C', 'D', 'E', 'F']

/** The ways a work's next release can stand, in the funnel's order. */
export const BOOKINGS = ['planned', 'overdue', 'undated'] as const

/**
 * Where a row's next release stands on `today`: its booking, or its planned
 * slot when nothing is booked - the date the cell shows, so the funnel and
 * the cell cannot disagree.
 */
export function bookingOf(
  row: Pick<CatalogueRow, 'next_release' | 'plan'>,
  today: string,
): (typeof BOOKINGS)[number] {
  const day = row.next_release?.scheduled_at ?? row.plan?.scheduled_at ?? null
  if (day === null) return 'undated'
  return day < today ? 'overdue' : 'planned'
}

/** Whether "and" is closed to a funnel holding this many ticks. */
export function andBlocked(column: FilterableColumn, ticks: number): boolean {
  return SINGLE_VALUED.has(column) && ticks >= 2
}

/** Whether a funnel reads "and" at all: the vibe has its own rule - any
 *  word on a line, every line ticked - and offers only with or without. */
export function combines(column: FilterableColumn): boolean {
  return column !== 'vibe'
}

/** How a funnel reads its ticks, the defaults filled in. */
export function logicOf(filters: ColumnFilters, column: FilterableColumn): Required<ColumnLogic> {
  const held = filters.logic?.[column]
  return { polarity: held?.polarity ?? 'include', combine: held?.combine ?? 'or' }
}

/** The filters with a funnel's reading changed, a default kept as absence. */
export function withLogic(
  filters: ColumnFilters,
  column: FilterableColumn,
  change: ColumnLogic,
): ColumnFilters {
  const next = { ...logicOf(filters, column), ...change }
  const kept: ColumnLogic = {
    ...(next.polarity === 'exclude' ? { polarity: next.polarity } : {}),
    ...(next.combine === 'and' ? { combine: next.combine } : {}),
  }
  const logic = { ...filters.logic }
  if (kept.polarity === undefined && kept.combine === undefined) delete logic[column]
  else logic[column] = kept
  return { ...filters, logic: Object.keys(logic).length === 0 ? undefined : logic }
}

/** The filters with a funnel's ticks changed: a second tick in a column of
 *  one value lets go of "and", which it can no longer mean. */
export function withTicks<K extends Exclude<FilterableColumn, 'title'>>(
  filters: ColumnFilters,
  column: K,
  ticks: ColumnFilters[K],
): ColumnFilters {
  const next = { ...filters, [column]: ticks }
  const count = Array.isArray(ticks) ? ticks.length : 0
  return andBlocked(column, count) && logicOf(next, column).combine === 'and'
    ? withLogic(next, column, { combine: 'or' })
    : next
}

/** A funnel emptied: its ticks and its reading both back to the start. */
export function clearedColumn(filters: ColumnFilters, column: FilterableColumn): ColumnFilters {
  return withLogic({ ...filters, [column]: undefined }, column, {
    polarity: 'include',
    combine: 'or',
  })
}

/** Whether a row passes a funnel: its ticks matched by any or every one,
 *  kept or dropped. */
function passes<T>(
  ticks: readonly T[],
  matches: (tick: T) => boolean,
  logic: Required<ColumnLogic>,
): boolean {
  const hit = logic.combine === 'and' ? ticks.every(matches) : ticks.some(matches)
  return logic.polarity === 'exclude' ? !hit : hit
}

/** The tick for works that show no vibe at all. */
export const NO_VIBE = 'none'

/** A tick of the vibe funnel: a word on one of the three lines. */
export function vibeTick(line: 'mood' | 'character' | 'complexity', key: string): string {
  return `${line}:${key}`
}

/** The column filters, as the header funnels tell them apart. */
export type FilterableColumn = Exclude<keyof ColumnFilters, 'logic'>

/** Whether one funnel is holding anything. An empty list and an empty string
 * both mean "no filter", so a person who unticks the last box is back to
 * everything without having to find a clear button. */
export function isColumnFiltered(filters: ColumnFilters, column: FilterableColumn): boolean {
  const held = filters[column]
  if (held === undefined) return false
  return typeof held === 'string' ? held.trim() !== '' : held.length > 0
}

/** True when any header funnel is narrowing the list. */
export function isNarrowedByColumns(filters: ColumnFilters = {}): boolean {
  return FILTERABLE_COLUMNS.some((column) => isColumnFiltered(filters, column))
}

const FILTERABLE_COLUMNS: FilterableColumn[] = [
  'title',
  'statuses',
  'stages',
  'tiers',
  'booking',
  'out',
  'covers',
  'collections',
  'tags',
  'marks',
  'vibe',
]

/**
 * Narrow by the header funnels. Applied after `narrow`, on what it left.
 *
 * Each funnel reads its ticks as it says (v0.139, FR-12 12.2): with any of
 * them by default - a person ticking two marks asks "which works carry
 * either" - or with all of them, or without any, or without all. The title's
 * ticks are its words. A work stands at one of the five stops and matches
 * its own; a work with no tier matches no tier, and the empty tick, since a
 * tier is earned rather than set. In a column of one value "and" over two
 * ticks is read as "or": the funnel does not offer it (`andBlocked`).
 */
export function narrowByColumns<Row extends ScoredWork & Partial<CatalogueRow>>(
  rows: Row[],
  filters: ColumnFilters,
  today: string = todayOf(),
): Row[] {
  const words = (filters.title ?? '').toLowerCase().split(/\s+/).filter(Boolean)
  const held = <T>(column: FilterableColumn, ticks: readonly T[] | undefined) => {
    if (ticks === undefined || ticks.length === 0) return undefined
    const logic = logicOf(filters, column)
    const combine = andBlocked(column, ticks.length) ? 'or' : logic.combine
    return { ticks, logic: { ...logic, combine } }
  }
  const title = held('title', words)
  const statuses = held('statuses', filters.statuses)
  const stages = held('stages', filters.stages?.map(stopOf))
  const tiers = held('tiers', filters.tiers)
  const booking = held('booking', filters.booking)
  const out = held('out', filters.out)
  const covers = held('covers', filters.covers)
  const collections = held('collections', filters.collections)
  const tags = held('tags', filters.tags)
  const marks = held('marks', filters.marks)
  const vibe = held('vibe', filters.vibe)

  return rows.filter((row) => {
    const lower = row.title.toLowerCase()
    if (title && !passes(title.ticks, (word) => lower.includes(word), title.logic)) return false
    if (statuses && !passes(statuses.ticks, (key) => row.status === key, statuses.logic))
      return false
    if (
      stages &&
      !passes(stages.ticks, (stop) => standsAt(row.stage, new Set([stop])), stages.logic)
    )
      return false
    const tierIs = (key: string) => (key === EMPTY_TICK ? row.tier === null : row.tier === key)
    if (tiers && !passes(tiers.ticks, tierIs, tiers.logic)) return false
    const stands = bookingOf({ next_release: row.next_release ?? null, plan: row.plan }, today)
    if (booking && !passes(booking.ticks, (key) => stands === key, booking.logic)) return false
    const fellIn = (days: readonly string[]) => (period: string) =>
      period === EMPTY_TICK ? days.length === 0 : days.some((day) => inPeriod(day, period))
    if (out && !passes(out.ticks, fellIn(row.out ?? []), out.logic)) return false
    if (covers && !passes(covers.ticks, fellIn(coverDays(row)), covers.logic)) return false
    const inCollection = (key: string) =>
      key === EMPTY_TICK ? row.collection_id === null : row.collection_id === key
    if (collections && !passes(collections.ticks, inCollection, collections.logic)) return false
    const tagged = (key: string) =>
      key === EMPTY_TICK ? row.tags.length === 0 : row.tags.includes(key)
    if (tags && !passes(tags.ticks, tagged, tags.logic)) return false
    const carries = (key: string) =>
      key === EMPTY_TICK ? row.marks.length === 0 : row.marks.includes(key)
    if (marks && !passes(marks.ticks, carries, marks.logic)) return false
    if (vibe) {
      const feels = feelsLike(row, new Set(vibe.ticks))
      if (vibe.logic.polarity === 'exclude' ? feels : !feels) return false
    }
    return true
  })
}

/**
 * Whether a row's vibe is among the ticks: on every line that has ticks, the
 * word the row shows is one of them - or the row shows nothing and "none" is
 * ticked.
 */
function feelsLike(row: ScoredWork, ticks: ReadonlySet<string>): boolean {
  return feels(row.vibe?.vibe, ticks)
}

/** The same rule for any vibe shown: a queue's release, a planned slot. */
export function feels(shown: Vibe | undefined, ticks: ReadonlySet<string>): boolean {
  if (shown === undefined) return ticks.has(NO_VIBE)
  const lines = (['mood', 'character', 'complexity'] as const).filter((line) =>
    [...ticks].some((tick) => tick.startsWith(`${line}:`)),
  )
  if (lines.length === 0) return false
  return lines.every((line) => {
    const said = shown[line]
    return said !== undefined && said !== null && ticks.has(vibeTick(line, said))
  })
}

/** The screens that draw the list of works: all of them, or the experiments
 *  (v1.36). What one is narrowed by is not the other's. */
export type ListOf = 'catalogue' | 'lab'

const keyOf = (key: string, of: ListOf) => (of === 'catalogue' ? key : `${key}.${of}`)

const COLUMN_FILTERS = 'catalogue.columnFilters'

/** The column filters last as long as the query filter does, beside it. */
export function loadColumnFilters(of: ListOf = 'catalogue'): ColumnFilters {
  return fromSpace(keyOf(COLUMN_FILTERS, of), isColumnFilters) ?? {}
}

export function saveColumnFilters(filters: ColumnFilters, of: ListOf = 'catalogue'): void {
  keepInSpace(keyOf(COLUMN_FILTERS, of), filters)
}

/** Only the shape is checked, as with `isFilter`: a stage or a tier the
 * profile no longer has narrows to nothing, which the count explains. */
function isColumnFilters(value: unknown): value is ColumnFilters {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  const candidate = value as Record<string, unknown>

  if (candidate.title !== undefined && typeof candidate.title !== 'string') return false
  if (!isListOf(candidate.statuses, 'string')) return false
  if (!isListOf(candidate.stages, 'number')) return false
  if (!isListOf(candidate.tiers, 'string')) return false
  for (const list of ['booking', 'out', 'covers', 'collections', 'tags'] as const) {
    if (!isListOf(candidate[list], 'string')) return false
  }
  if (!isListOf(candidate.vibe, 'string')) return false
  if (!isLogic(candidate.logic)) return false
  return isListOf(candidate.marks, 'string')
}

function isLogic(value: unknown): boolean {
  if (value === undefined) return true
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  return Object.values(value as Record<string, unknown>).every((one) => {
    if (typeof one !== 'object' || one === null) return false
    const { polarity, combine } = one as Record<string, unknown>
    return (
      (polarity === undefined || polarity === 'include' || polarity === 'exclude') &&
      (combine === undefined || combine === 'or' || combine === 'and')
    )
  })
}

function isListOf(value: unknown, type: 'string' | 'number'): boolean {
  if (value === undefined) return true
  return Array.isArray(value) && value.every((item) => typeof item === type)
}

/**
 * Order the rows.
 *
 * Unscored works sort last whichever way the score column points: they are not
 * the worst, they are unjudged, and burying the ranked ones under them would
 * make "worst first" useless. Sorting is stable on the title, so a column of
 * ties keeps a predictable order instead of shuffling between renders.
 */
export function sortRows(rows: CatalogueRow[], sort: Sort, axes?: VibeAxes): CatalogueRow[] {
  const sign = sort.direction === 'asc' ? 1 : -1
  const valueOf = (row: CatalogueRow, column: SortColumn) =>
    column === 'vibe' ? vibeRank(axes, row) : plainValueOf(row, column)
  const presence = (a: CatalogueRow, b: CatalogueRow, column: SortColumn) => {
    const has = (row: CatalogueRow) => valueOf(row, column) !== null
    if (has(a) === has(b)) return 0
    return has(a) ? -1 : 1
  }
  const compare = (a: CatalogueRow, b: CatalogueRow, column: SortColumn) => {
    const left = valueOf(a, column)
    const right = valueOf(b, column)
    if (left === null || right === null) return 0
    return typeof left === 'number' && typeof right === 'number'
      ? left - right
      : String(left).localeCompare(String(right))
  }

  return [...rows].sort((a, b) => {
    // Absence is settled before the direction is applied. Ranking it with the
    // rest and flipping the sign would float unjudged works to the top of a
    // descending sort — measured, not assumed: it is what the first version of
    // this did.
    const missing = presence(a, b, sort.column)
    if (missing !== 0) return missing

    const ranked = compare(a, b, sort.column)
    if (ranked !== 0) return ranked * sign
    return a.title.localeCompare(b.title)
  })
}

/**
 * Where a row stands by what it feels like (v0.169): the place of its mood
 * on the profile's line, then of its character, then of its complexity - the
 * order the owner wrote the words in, which runs from one end of each line
 * to the other. A line left unsaid stands at the neutral word, as the mark
 * draws it; a work that shows no vibe is absent and sorts last.
 */
function vibeRank(axes: VibeAxes | undefined, row: CatalogueRow): number | null {
  const shown = resolveVibe(axes, row.vibe?.vibe)
  if (axes === undefined || shown === null) return null
  return (
    axes.moods.indexOf(shown.mood) * 10_000 +
    axes.characters.indexOf(shown.character) * 100 +
    axes.complexities.indexOf(shown.complexity)
  )
}

function plainValueOf(
  row: CatalogueRow,
  column: Exclude<SortColumn, 'vibe'>,
): string | number | null {
  switch (column) {
    case 'title':
      return row.title
    case 'total':
      return row.total
    // One not asked about often enough has none, and is last either way.
    case 'place':
      return row.place?.place ?? null
    case 'compared':
      return row.place?.answers ?? null
    case 'moved':
      return row.place?.moved ?? null
    case 'status':
      return row.status
    case 'versions':
      return row.version_count
    case 'stage':
      // Unjudged is not zero, so it sorts as absent and lands last with
      // everything else nobody has answered for.
      return row.stage
    case 'release':
      // Nothing booked is absent, not far off: it sorts last either way.
      return row.next_release?.scheduled_at ?? null
    // The last time it went out; what never did is absent.
    case 'out':
      return row.out?.[0] ?? null
    case 'cover':
      return row.cover_at ?? null
    // Not yet read from YouTube Studio is absent, not none (v0.160).
    case 'views':
      return row.views ?? null
    case 'created':
      return row.created_at
    case 'updated':
      return row.updated_at
  }
}

const SORT_KEY = 'kilna.catalogue.sort'

/**
 * Just enough of `localStorage` to be handed a fake one.
 *
 * The test runner has no DOM on purpose — component tests belong with the wider
 * testing pass in the 0.41 block — so rather than pull in `jsdom` for two
 * functions, the storage is a parameter and the browser's is the default.
 */
export interface SortStore {
  getItem: (key: string) => string | null
  setItem: (key: string, value: string) => void
}

/**
 * The sort survives a restart; the filters deliberately do not.
 *
 * Sorting is how a person prefers to read the table — a standing choice. A
 * filter is about the next thing they are doing, and finding the catalogue
 * still hiding most of it a day later reads as data loss rather than a setting.
 * The predecessor drew the same line for the same reason.
 */
export function loadSort(store: SortStore = localStorage): Sort {
  try {
    const raw = store.getItem(SORT_KEY)
    if (raw === null) return DEFAULT_SORT

    const parsed: unknown = JSON.parse(raw)
    return isSort(parsed) ? parsed : DEFAULT_SORT
  } catch {
    // A corrupt or unreadable value is not worth a broken screen.
    return DEFAULT_SORT
  }
}

export function saveSort(sort: Sort, store: SortStore = localStorage): void {
  try {
    store.setItem(SORT_KEY, JSON.stringify(sort))
  } catch {
    // Storage full or blocked: the table still sorts, it just forgets.
  }
}

const COLUMNS: SortColumn[] = [
  'title',
  // Missing from this list when the stage sort arrived, so a stage sort was
  // remembered and then refused on the next open, quietly resetting to the
  // score. The list is what `valueOf` switches on, and the two must agree.
  'stage',
  'vibe',
  'total',
  'place',
  'compared',
  'moved',
  'status',
  'versions',
  'release',
  'out',
  'cover',
  'views',
  'created',
  'updated',
]

/**
 * Whether a stored value still describes a sort this build understands.
 *
 * A column removed in a later version would otherwise come back from storage
 * and reach `valueOf`, which has no case for it.
 */
function isSort(value: unknown): value is Sort {
  if (typeof value !== 'object' || value === null) return false
  const candidate = value as Partial<Sort>
  return (
    COLUMNS.includes(candidate.column as SortColumn) &&
    (candidate.direction === 'asc' || candidate.direction === 'desc')
  )
}

const FILTER = 'catalogue.filter'

/**
 * The filter the catalogue of this space was left with, a restart included.
 *
 * Until v0.245 closing the window was the reset: the predecessor kept its
 * filter across restarts, and finding the catalogue still hiding most of the
 * library a day later read as data loss. That one said nothing of it. Here
 * the box spells the filter out, the count says how many of how many are
 * shown and the button beside it puts every filter down - so what is found
 * narrowed says so, and the person comes back to where they were (ADR 0141).
 *
 * A value of the wrong shape shows everything, which is the safe way to be
 * wrong.
 */
export function loadFilter(of: ListOf = 'catalogue'): CatalogueFilter {
  return fromSpace(keyOf(FILTER, of), isFilter) ?? {}
}

export function saveFilter(filter: CatalogueFilter, of: ListOf = 'catalogue'): void {
  keepInSpace(keyOf(FILTER, of), filter)
}

/**
 * Whether a stored value still describes a filter this build understands.
 *
 * Only the shape is checked, not the values: a status or a kind comes from the
 * profile and can legitimately be anything, and a filter naming one that no
 * longer exists narrows to nothing rather than breaking - which the "showing
 * none of M" state already explains. A `gap` is different, because `hasGap`
 * switches on it exhaustively and an unknown one would fall through.
 */
function isFilter(value: unknown): value is CatalogueFilter {
  // An array is `typeof 'object'` too, and every field of one reads as
  // `undefined` - so `[1, 2]` passed every check below and came back as a
  // filter. Found by mutation testing the guard above it.
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  const candidate = value as Record<string, unknown>

  for (const field of [
    'search',
    'status',
    'kind',
    'tier',
    'tag',
    'collection',
    'mood',
    'character',
    'complexity',
    'released',
    'cover',
  ] as const) {
    const held = candidate[field]
    if (held !== undefined && typeof held !== 'string') return false
  }

  if (candidate.bookmarked !== undefined && candidate.bookmarked !== true) return false

  // A slice is switched on exhaustively too.
  const repeats = candidate.repeats
  if (repeats !== undefined && !REPEAT_SLICES.includes(repeats as RepeatSlice)) return false

  const gap = candidate.gap
  return gap === undefined || GAPS.includes(gap as Gap)
}

/**
 * What clicking a column header does.
 *
 * The same column flips direction; a different one starts at the direction that
 * answers the question being asked — highest score first, but titles from A.
 */
export function toggleSort(current: Sort, column: SortColumn): Sort {
  if (current.column === column) {
    return { column, direction: current.direction === 'asc' ? 'desc' : 'asc' }
  }
  return { column, direction: ASCENDING_FIRST.includes(column) ? 'asc' : 'desc' }
}

/**
 * Columns whose first click should read forwards.
 *
 * A number or a date is nearly always asked about from the top — the best score,
 * the most recent edit. Words are asked about from A, and a status reads in the
 * order the profile lists it, which alphabetical at least keeps stable. The
 * next release is the one date asked about from the near end: what goes out
 * soonest is the question, and a year out is the answer to nothing.
 */
const ASCENDING_FIRST: SortColumn[] = ['title', 'place', 'status', 'release']

/** Every column the table can draw. */
export type ColumnId =
  | 'id'
  | 'title'
  | 'marks'
  | 'status'
  | 'stage'
  | 'vibe'
  | 'total'
  | 'place'
  | 'compared'
  | 'moved'
  | 'versions'
  | 'release'
  | 'out'
  | 'cover'
  | 'views'
  | 'collection'
  | 'tags'
  | 'derived'
  | 'created'
  | 'updated'

/** In the order the column picker lists the hidden ones: the mockup's order
 * for the columns it draws, then the dates. */
export const ALL_COLUMNS: ColumnId[] = [
  'id',
  'title',
  'marks',
  'status',
  'stage',
  'vibe',
  'total',
  'place',
  'compared',
  'moved',
  'versions',
  'release',
  'out',
  'cover',
  'views',
  'collection',
  'tags',
  'derived',
  'created',
  'updated',
]

/**
 * What the catalogue shows until someone says otherwise: the mockup's
 * columns, which read a row from what the work is to when it goes out and
 * whether it can.
 *
 * The identifier is off: it matters when talking to the assistant or to a
 * plugin, not when reading down a list of titles. The predecessor showed it
 * always and it earned its place in exactly one workflow. The dates are off
 * too - when a work was scored, added or edited is a sort, and the table
 * answers it by ordering rather than by a column of days.
 */
export const DEFAULT_COLUMNS: ColumnId[] = [
  'title',
  'marks',
  'status',
  'stage',
  'vibe',
  'total',
  'versions',
  'release',
]

/** The columns the answers about pairs fill (v1.39). */
const PLACE_COLUMNS: readonly ColumnId[] = ['place', 'compared', 'moved']

/** Whether a table drawn so has to know where the works stand. */
export const readsPlaces = (columns: readonly ColumnId[], sort: Sort): boolean =>
  [...columns, sort.column].some((id) => (PLACE_COLUMNS as readonly string[]).includes(id))

/**
 * The columns a table is drawn with: the chosen ones, and the place beside the
 * title while the table stands in its order. A list in an order it does not
 * show reads as no order at all, and choosing a column to look once is a change
 * to put back.
 */
export function drawnColumns(columns: ColumnId[], sort: Sort): ColumnId[] {
  if (sort.column !== 'place' || columns.includes('place')) return columns
  const missing = PLACE_COLUMNS.filter((id) => !columns.includes(id))
  const after = columns.indexOf('title') + 1
  return [...columns.slice(0, after), ...missing, ...columns.slice(after)]
}

/** The title carries the row's identity and its link; it cannot be turned off. */
export const REQUIRED_COLUMN: ColumnId = 'title'

/** The columns v0.79 added to the default list. Its third, Ready, went into
 *  the next release's cell in v0.140. */
const INTRODUCED: readonly ColumnId[] = ['status', 'release']

/** Columns that came after: the vibe (v0.124). Shown in a list the person
 *  has not made their own, wherever it does not name them yet - a list that
 *  names Status was not written knowing of these. */
const INTRODUCED_LATER: readonly ColumnId[] = ['vibe']

const COLUMNS_CHOSEN_KEY = 'kilna.catalogue.columnsChosen'

/**
 * A stored column list from before v0.79, shown with the columns it could not
 * have named, each after the column it follows in the default list.
 *
 * A profile that ever saved its columns keeps that list, and the list cannot
 * name Status, Next release and Ready - they did not exist. Left alone, the
 * columns the owner asked for would never appear for anyone who once chose
 * columns. They are shown rather than written: the catalogue wrote the
 * profile on opening once, and a write nobody made is a line in the history
 * and an undo step nobody asked for (removed in v0.77). The first choice the
 * person makes in the picker is stored as it is, and from then on `chosen`
 * says their list is theirs - a column they hid stays hidden.
 *
 * A list that already names any of the three was chosen knowing them.
 */
export function withIntroduced(list: ColumnId[], chosen: boolean): ColumnId[] {
  if (chosen) return list
  const knew = INTRODUCED.some((id) => list.includes(id))
  const out = [...list]
  for (const id of [...(knew ? [] : INTRODUCED), ...INTRODUCED_LATER]) {
    if (out.includes(id)) continue
    const before = DEFAULT_COLUMNS.slice(0, DEFAULT_COLUMNS.indexOf(id))
      .reverse()
      .find((other) => out.includes(other))
    out.splice(before === undefined ? out.length : out.indexOf(before) + 1, 0, id)
  }
  return out
}

/** Whether a column choice was made on this machine since v0.79. */
export function loadColumnsChosen(store: SortStore = localStorage): boolean {
  try {
    return store.getItem(COLUMNS_CHOSEN_KEY) === '1'
  } catch {
    return false
  }
}

export function saveColumnsChosen(store: SortStore = localStorage): void {
  try {
    store.setItem(COLUMNS_CHOSEN_KEY, '1')
  } catch {
    // Blocked storage: the new columns show again next time, which is the
    // lesser surprise than a choice that is lost.
  }
}

/**
 * A stored list of column ids, made safe to draw.
 *
 * The order is kept as stored: it is the order the table draws, and the one
 * the person made. Unknown ids are dropped rather than rejected wholesale: a
 * column removed in a later build should not cost the rest of the layout. Everything
 * hidden is indistinguishable from a corrupt value, and an empty table
 * teaches nobody anything, so that falls back to the default.
 */
export function sanitizeColumns(parsed: unknown): ColumnId[] {
  if (!Array.isArray(parsed)) return DEFAULT_COLUMNS
  const known = parsed.filter((id): id is ColumnId => ALL_COLUMNS.includes(id as ColumnId))
  const shown = known.includes(REQUIRED_COLUMN) ? known : [REQUIRED_COLUMN, ...known]
  return shown.length > 1 || known.includes(REQUIRED_COLUMN) ? shown : DEFAULT_COLUMNS
}

/**
 * The columns the catalogue opens with: the profile's, or the default when
 * the profile names none.
 *
 * The profile is the home of the list since v0.50 - a novel and a record are
 * read down different columns, so the choice belongs to the craft, not to the
 * machine. Until v0.77 a profile without columns was first given whatever
 * this machine had remembered from before; every workspace had made that
 * move, so the machine's copy is gone.
 */
export function columnsFor(profileColumns: string[] | null | undefined): ColumnId[] {
  return sanitizeColumns(profileColumns)
}

/** The slice of a profile the column choice reads and writes. */
export interface ColumnHome {
  catalogue_columns?: string[] | null
  catalogue_columns_by_kind?: Record<string, string[]> | null
}

/**
 * The columns for the table as it is narrowed: a kind's own list when the
 * profile keeps one for it, the profile's list otherwise.
 *
 * A video is read down other columns than a song, and the catalogue narrowed
 * to videos is the moment that shows. A kind that was never given columns of
 * its own reads down the shared list rather than the default, so narrowing
 * never costs a person the layout they already chose.
 */
export function columnsForKind(home: ColumnHome, kind: string | undefined): ColumnId[] {
  const own = kind === undefined ? undefined : home.catalogue_columns_by_kind?.[kind]
  return Array.isArray(own) ? sanitizeColumns(own) : columnsFor(home.catalogue_columns)
}

/**
 * The profile fields to write so that `columnsForKind` answers `next` for
 * this kind — and only for it: choosing columns while narrowed to videos
 * must not change how songs are read.
 */
export function withColumns(
  home: ColumnHome,
  kind: string | undefined,
  next: ColumnId[],
): ColumnHome {
  if (kind === undefined) return { catalogue_columns: next }
  return {
    catalogue_columns_by_kind: { ...(home.catalogue_columns_by_kind ?? {}), [kind]: next },
  }
}

/**
 * Turn a column on or off.
 *
 * The stored order is the drawn order, since columns can be put in an order
 * of one's own: a column turned back on goes to the end, where it is found
 * without looking, and is dragged from there to where it belongs. Until v0.74
 * the list was re-sorted into `ALL_COLUMNS` on every toggle, which would
 * undo any order a person had made.
 */
export function toggleColumn(current: ColumnId[], column: ColumnId): ColumnId[] {
  if (column === REQUIRED_COLUMN) return current

  return current.includes(column) ? current.filter((id) => id !== column) : [...current, column]
}

/**
 * Put a column at a position, counted in the list it ends up in.
 *
 * `to` is clamped rather than refused: a keyboard nudging the first column
 * further up means "leave it first", not "do nothing and beep". A column the
 * list does not hold cannot be moved and the list comes back untouched.
 */
export function moveColumn(current: ColumnId[], column: ColumnId, to: number): ColumnId[] {
  const from = current.indexOf(column)
  if (from === -1) return current

  const target = Math.max(0, Math.min(current.length - 1, to))
  if (target === from) return current

  const without = current.filter((id) => id !== column)
  return [...without.slice(0, target), column, ...without.slice(target)]
}

/** The per-machine widths a person dragged, by column, in pixels. */
export type ColumnWidths = Partial<Record<ColumnId, number>>

const WIDTHS_KEY = 'kilna.catalogue.widths'

/** Narrower than this and a column is a stripe with nothing readable in it. */
export const MIN_COLUMN_WIDTH = 56

/**
 * The widths survive a restart and stay on this machine.
 *
 * They are not on the profile beside the columns, because a width is a fact
 * about a screen: the pixels that fit a title on a laptop are not the pixels
 * that fit it on a monitor, and following the profile to a second machine
 * would carry the wrong answer there. The sort draws the same line.
 */
export function loadWidths(store: SortStore = localStorage): ColumnWidths {
  try {
    const raw = store.getItem(WIDTHS_KEY)
    if (raw === null) return {}
    return sanitizeWidths(JSON.parse(raw))
  } catch {
    return {}
  }
}

export function saveWidths(widths: ColumnWidths, store: SortStore = localStorage): void {
  try {
    store.setItem(WIDTHS_KEY, JSON.stringify(widths))
  } catch {
    // Storage full or blocked: the table still draws, it just forgets.
  }
}

/** Unknown columns and unusable numbers are dropped one by one, as with the
 * column list: a column removed in a later build should not cost the rest. */
function sanitizeWidths(parsed: unknown): ColumnWidths {
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return {}
  const widths: ColumnWidths = {}
  for (const [id, value] of Object.entries(parsed)) {
    if (!ALL_COLUMNS.includes(id as ColumnId)) continue
    if (typeof value !== 'number' || !Number.isFinite(value)) continue
    widths[id as ColumnId] = Math.max(MIN_COLUMN_WIDTH, Math.round(value))
  }
  return widths
}

/** How the rows are gathered into blocks, in the order the menu offers them. */
export const GROUPINGS = ['none', 'status', 'tier', 'collection'] as const
export type GroupBy = (typeof GROUPINGS)[number]

export interface Group<Row extends ScoredWork = ScoredWork> {
  /** The value shared by the rows, or null for the block holding those without one. */
  key: string | null
  rows: Row[]
}

/**
 * Gather the rows into blocks, keeping the sort inside each.
 *
 * By collection since v0.92, when the screen that makes collections arrived;
 * until then the column existed and grouping by it was held back, because
 * offering to group by something nobody could see or make promised it twice.
 *
 * Blocks come out in the order the rows already had, so the sort still decides
 * which block leads — a catalogue grouped by tier and sorted by score opens on
 * the tier holding the best work. Rows with no value form a block of their own,
 * last, for the same reason absence sorts last within a column.
 */
export function groupRows<Row extends ScoredWork>(rows: Row[], by: GroupBy): Group<Row>[] {
  if (by === 'none') return [{ key: null, rows }]

  const blocks = new Map<string, Row[]>()
  const without: Row[] = []

  for (const row of rows) {
    const key = by === 'status' ? row.status : by === 'tier' ? row.tier : row.collection_id
    if (key === null || key === '') {
      without.push(row)
      continue
    }

    const block = blocks.get(key)
    if (block) block.push(row)
    else blocks.set(key, [row])
  }

  const grouped: Group<Row>[] = [...blocks].map(([key, block]) => ({ key, rows: block }))
  if (without.length > 0) grouped.push({ key: null, rows: without })
  return grouped
}
