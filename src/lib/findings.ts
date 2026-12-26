import type { Rhythm, WorkPlan } from '@/lib/api/types'
import type { Weekday } from '@/lib/api/generated/Weekday'
import type {
  Dismissal,
  FocusNote,
  Label,
  ProfileConfig,
  ScheduledRelease,
  ScoredWork,
  Tier,
} from '@/lib/api/types'
import { weekStart } from '@/lib/calendarPeriod'
import { formatDay, formatMonth } from '@/lib/format'
import { goalChoices, goalKey } from '@/lib/rhythm'
import { addDays, daysInMonth, monthKey, monthOf, shiftMonth } from '@/lib/month'
import { daysBetween, isQuiet } from '@/lib/readiness'
import { say as sayLabel } from '@/lib/useProfile'

/**
 * What the workspace notices about itself.
 *
 * A finding is a complaint with a subject: *this* work, or *this* release, and
 * what is off about it. Nothing here writes anything — a finding is read, and
 * the only thing offered alongside it is a profile action, which lands in a
 * chat like any other. The assistant proposes; the person applies.
 *
 * **Only what can still be done.** The rule comes from the predecessor getting
 * it wrong: its first weak-scheduled finding listed ten works that had already
 * gone out, offering to pull published releases off the calendar. Every finding
 * below therefore excludes what is finished — released work, past dates, work
 * that has been shelved.
 *
 * The dashboard reads the same two lists for its own sections, and takes some
 * of these as its own on purpose: a stale score and judged work with nothing
 * booked each have one move that answers them, so they are drawn as decisions
 * with that move on a button, and the unscored are listed whole. The rest stand
 * beside the decisions as complaints that outlive the day (`lib/dashboard`).
 *
 * Nothing here is stored. A finding is derived on every read and leaves on its
 * own the moment its complaint stops being true — which is why the board has no
 * pin for one and no order of its own: there is nothing to keep. What the person
 * decides *about* a finding is the one thing derivation cannot know, and
 * [`visible`] is where that decision is applied.
 */

/** What kind of complaint this is. The key is stable — v0.34 stores it. */
export type FindingKind =
  /** Nothing has judged it, so nothing can rank it. */
  | 'unscored'
  /** The score describes a draft that has since been rewritten. */
  | 'stale-score'
  /** Judged and ready, but nothing is booked. */
  | 'ready-unscheduled'
  /** The weakest tier holding a slot while stronger work waits. */
  | 'weak-scheduled'
  /** A draft nobody has touched in a long time. */
  | 'stale-draft'
  /** Out for a few days, and the record still holds no address for it (v0.97). */
  | 'no-link'
  /** Its day has passed and it is still planned: it went out unmarked, or it
   *  did not go out and needs another day (v0.97). */
  | 'unmarked'
  /** A month holds fewer releases than the profile's rhythm makes room for
   *  (v0.104). About the plan, not a work: it has no work and opens the
   *  calendar on the month. */
  | 'rhythm-gap'
  /** A month holds fewer releases of a tier, or of a kind of work, than the
   *  profile's goal for a month asks (v0.111). About the plan, as a gap in
   *  the rhythm is: it opens the calendar on the month. */
  | 'rhythm-goal'
  /** A line of the board whose day has come (v0.105): written by the person,
   *  said on the day. Opens its work when it has one. */
  | 'line-due'
  /** A work's planned slot is near or past its day and nothing of it is
   *  booked yet (v0.138, FR-11): said from the profile's lead days before. */
  | 'work-plan-due'
  /** Old works a month asks to be scored again (v1.39, ADR 0206). About the
   *  marks, not a work: it opens the screen they are given on. */
  | 'score-again'
  /** A seasonal playlist is due on the channel's page, or off it (v0.252).
   *  This one and the rest are about a playlist: `lib/playlistChecks`. */
  | 'playlist-season'
  /** Releases that went out and stand in no playlist by subject. */
  | 'playlist-none'
  /** A playlist holds releases nobody can open any more. */
  | 'playlist-closed'
  /** A playlist holds shorts, which are watched in a feed of their own. */
  | 'playlist-short'
  /** A playlist has had nothing in it for a while. */
  | 'playlist-empty'
  /** Playlists stand otherwise on the channel than here (v0.253):
   *  `lib/channelApart`. */
  | 'playlist-channel'

export interface Finding {
  kind: FindingKind
  /** The work this is about. */
  workId: string
  title: string
  /**
   * What the complaint *is*, as a stable string.
   *
   * v0.34 hides a finding by remembering this: the same complaint stays quiet,
   * a changed one is news again. "missing: cover" and "missing: cover, audio"
   * are different complaints about the same work, and the second deserves to
   * be seen even if the first was dismissed.
   */
  complaint: string
  /** The profile action that would answer it, when one does. */
  action?: string
  /** What the sentence says besides the title: a month, a count. */
  params?: Record<string, string | number>
  /** Where it is answered when that is not a work: the calendar, on a day; a
   *  playlist. */
  to?: { path: string; day?: string }
}

/** How long a draft may sit untouched before it counts as stalled. */
export const STALE_DRAFT_DAYS = 30

/**
 * How many days a release may be out before a missing link is worth saying:
 * the link usually lands the day it goes out, or the next, and a complaint
 * the same evening would only be about the person not being done yet.
 */
export const NO_LINK_AFTER_DAYS = 2

/** What a work must have gone through to be worth chasing. */
function isOpen(work: ScoredWork): boolean {
  return work.released === 0
}

/**
 * Everything worth mentioning, in a stable order.
 *
 * `actions` are the profile's prompt keys; a finding only offers one that
 * actually exists, so a profile that dropped its scoring action simply gets a
 * finding with nothing attached rather than a button that fails.
 */
export function findings(
  works: readonly ScoredWork[],
  calendar: readonly ScheduledRelease[],
  config: Pick<ProfileConfig, 'work_kinds' | 'prompts'>,
  today: string,
): Finding[] {
  const actions = new Set(config.prompts.map((prompt) => prompt.key))
  const offer = (key: string) => (actions.has(key) ? key : undefined)

  const found: Finding[] = []
  // A work of a kind nobody judges - an audio release, a publication in a
  // profile whose clips name no axes - speaks through the work it was made
  // from (v0.86): its score, its staleness and its readiness are the song's,
  // and the song is where they are chased. Asking it for a score would put
  // every audio release on the board as "unscored".
  const judged = new Set(
    config.work_kinds.filter((kind) => (kind.axes ?? []).length > 0).map((kind) => kind.key),
  )

  for (const work of works) {
    if (!isOpen(work)) continue
    if (!judged.has(work.kind)) continue

    // Neither the score a work lacks nor the one it has outgrown is chased
    // for a kind not to be reminded of its score (v0.268).
    const quiet = isQuiet(config, work.kind, { kind: 'score' })

    if (work.total === null) {
      if (!quiet) {
        found.push({
          kind: 'unscored',
          workId: work.work_id,
          title: work.title,
          complaint: 'unscored',
          action: offer('score'),
        })
      }
      // An unscored work cannot also have a stale score, and chasing it to
      // publish something nothing has judged would be the wrong advice.
      continue
    }

    if (work.stale && !quiet) {
      found.push({
        kind: 'stale-score',
        workId: work.work_id,
        title: work.title,
        // The date is part of the complaint: rewriting it again is news.
        complaint: `stale-score:${work.scored_at ?? ''}`,
        action: offer('score'),
      })
    }

    if (work.scheduled === 0) {
      found.push({
        kind: 'ready-unscheduled',
        workId: work.work_id,
        title: work.title,
        complaint: 'ready-unscheduled',
      })
    }

    const idle = daysBetween(work.updated_at.slice(0, 10), today)
    if (idle >= STALE_DRAFT_DAYS && work.scheduled === 0) {
      found.push({
        kind: 'stale-draft',
        workId: work.work_id,
        title: work.title,
        // Bucketed by month rather than exact days: a complaint that changes
        // every morning would resurface every morning once hidden.
        complaint: `stale-draft:${Math.floor(idle / 30)}`,
        action: offer('polish') ?? offer('critique'),
      })
    }
  }

  found.push(...weakScheduled(works, calendar, config, today))
  found.push(...afterTheDay(calendar, today))

  // Stable across renders and across runs: the same workspace produces the
  // same order, which is what lets v0.34 tell a new finding from a moved one.
  return found.sort((a, b) => a.kind.localeCompare(b.kind) || a.title.localeCompare(b.title))
}

/**
 * Slots held by the weakest tier while stronger work waits its turn.
 *
 * Only worth saying when there is something to swap in: "this is weak" with
 * nothing better available is a complaint about the work, not about the plan,
 * and the calendar already shows the score.
 */
function weakScheduled(
  works: readonly ScoredWork[],
  calendar: readonly ScheduledRelease[],
  config: Pick<ProfileConfig, 'work_kinds'>,
  today: string,
): Finding[] {
  // The union across every kind, once per key: a finding about the plan as a
  // whole has no single work in hand to read a vocabulary from.
  const tiers = new Map<string, Tier>()
  for (const kind of config.work_kinds) {
    for (const tier of kind.tiers ?? []) {
      if (!tiers.has(tier.key)) tiers.set(tier.key, tier)
    }
  }
  const weakest = [...tiers.values()].sort((a, b) => a.min - b.min)[0]
  if (weakest === undefined) return []

  // What could take the slot instead: judged, unbooked, and stronger than the
  // floor. Without one of these the finding has no advice to give.
  const waiting = works.some(
    (work) =>
      isOpen(work) && work.scheduled === 0 && work.tier !== null && work.tier !== weakest.key,
  )
  if (!waiting) return []

  return (
    calendar
      .filter((entry) => entry.released_at === null && entry.scheduled_at !== null)
      // A date that has passed cannot be given to anyone else.
      .filter((entry) => daysBetween(today, entry.scheduled_at as string) >= 0)
      .filter((entry) => entry.tier === weakest.key)
      // A date settled by hand is a decision, not an oversight.
      .filter((entry) => entry.slot_pinned_at === null)
      .map((entry) => ({
        kind: 'weak-scheduled' as const,
        workId: entry.work_id,
        title: entry.work_title,
        complaint: `weak-scheduled:${entry.scheduled_at ?? ''}`,
      }))
  )
}

/**
 * Releases whose record lags behind what happened (v0.97): out for days
 * with no address kept for them, or planned for a day that has passed and
 * never marked.
 *
 * Both are about the day after - the one thing a calendar does not chase on
 * its own - and both can still be done: the link written, the mark made, the
 * day moved. The complaint names the release and, for a passed day, the day:
 * moving it to another day that passes is news again.
 */
function afterTheDay(calendar: readonly ScheduledRelease[], today: string): Finding[] {
  const found: Finding[] = []
  for (const entry of calendar) {
    if (entry.status === 'released') {
      if (entry.url !== null && entry.url.trim() !== '') continue
      const out = (entry.released_at ?? entry.scheduled_at ?? '').slice(0, 10)
      if (out === '' || daysBetween(out, today) < NO_LINK_AFTER_DAYS) continue
      found.push({
        kind: 'no-link',
        workId: entry.work_id,
        title: entry.work_title,
        complaint: `no-link:${entry.id}`,
      })
    } else if (entry.scheduled_at !== null && daysBetween(entry.scheduled_at, today) >= 1) {
      found.push({
        kind: 'unmarked',
        workId: entry.work_id,
        title: entry.work_title,
        complaint: `unmarked:${entry.id}:${entry.scheduled_at}`,
      })
    }
  }
  return found
}

/**
 * What is left after the person has answered some of it.
 *
 * A dismissal remembers the *complaint*, not the work and not the kind. The
 * same complaint stays quiet; a changed one is news again. That distinction is
 * the whole reason v0.33 rounded the unstable complaints to months — a
 * complaint that changed every morning would come back every morning, and
 * hiding would mean nothing.
 */
export function visible(found: readonly Finding[], dismissed: readonly Dismissal[]): Finding[] {
  const answered = new Set(dismissed.map((row) => keyOf(row.kind, row.work_id, row.complaint)))
  return found.filter(
    (finding) => !answered.has(keyOf(finding.kind, finding.workId, finding.complaint)),
  )
}

/**
 * One finding as one string, the same one `visible` matches a dismissal by.
 *
 * For a caller that has to tell findings apart - the dashboard draws some of
 * them as decisions and must leave exactly those out of the list beside them.
 */
export function identify(finding: Finding): string {
  return keyOf(finding.kind, finding.workId, finding.complaint)
}

/**
 * The three things that identify a complaint, as one string.
 *
 * Joined on a separator no id, kind or complaint can hold. A complaint carries
 * a date or a count, and a separator one of them could contain would let two
 * different complaints collapse into the same key — hiding one would silently
 * hide the other.
 */
function keyOf(kind: string, workId: string, complaint: string): string {
  return [kind, workId, complaint].join(SEPARATOR)
}

/** A control character, so it cannot appear in an id or a complaint. */
const SEPARATOR = '\u0001'

/** What `dismiss_finding` needs to remember this one. */
export function dismissalKey(finding: Finding) {
  return { kind: finding.kind, work_id: finding.workId, complaint: finding.complaint }
}

/**
 * The tab of a work where a complaint is answered, when there is one.
 *
 * A stalled draft names no single place: it is moved by writing, and which
 * version to write into is the person's call, so it opens the work where a
 * work opens.
 */
export function answeredOn(kind: FindingKind): 'score' | 'overview' | undefined {
  switch (kind) {
    case 'unscored':
    case 'stale-score':
      return 'score'
    // The release is written, marked and moved on the overview, its one
    // home since v0.90: a missing link and a passed day are answered there.
    case 'ready-unscheduled':
    case 'weak-scheduled':
    case 'no-link':
    case 'unmarked':
      return 'overview'
    case 'stale-draft':
    case 'rhythm-gap':
    case 'rhythm-goal':
    case 'line-due':
      return undefined
  }
}

/** The weekday of a `YYYY-MM-DD`, as a rhythm names it. */
const WEEKDAY_OF: readonly Weekday[] = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat']

/**
 * The room a month's grid of weekdays makes from `from` to `last` (v0.150,
 * FR-20): its days of those weekdays, held to the month's target by the
 * rhythm's rules - a month of too many leaves the surplus out, a month of
 * too few gains its floating slots while it is still whole.
 */
function gridRoom(
  rhythm: Pick<Rhythm, 'monthly_target' | 'overflow' | 'shortage'>,
  weekdays: readonly Weekday[],
  from: string,
  first: string,
  last: string,
): number {
  let whole = 0
  let ahead = 0
  for (let day = first; day <= last; day = addDays(day, 1)) {
    const at = WEEKDAY_OF[new Date(`${day}T12:00:00Z`).getUTCDay()]
    if (at === undefined || !weekdays.includes(at)) continue
    whole += 1
    if (day >= from) ahead += 1
  }
  const target = rhythm.monthly_target
  if (target === undefined) return ahead
  if (whole > target && rhythm.overflow === 'skip_weakest') return Math.min(ahead, target)
  if (whole < target && rhythm.shortage === 'add_floating_peak' && from === first) return target
  return ahead
}

/** One month against the rhythm: what it holds, and what it is meant to. */
export interface RhythmMonth {
  /** The month's first day. */
  first: string
  title: string
  booked: number
  room: number
}

/**
 * This month and the next one against the space's rhythm (v1.19): how many
 * releases each holds, out or booked, of how many it has room for. Empty for
 * a space with no rhythm.
 */
export function rhythmMonths(
  calendar: readonly ScheduledRelease[],
  rhythm: Rhythm | null | undefined,
  today: string,
): RhythmMonth[] {
  if (rhythm === null || rhythm === undefined) return []
  const weekdays = rhythm.weekdays ?? []
  if (weekdays.length === 0 && rhythm.every_days < 1) return []
  const now = monthOf(today)
  return [now, shiftMonth(now, 1)].map((real) => {
    const first = `${monthKey(real)}-01`
    const last = `${monthKey(real)}-${daysInMonth(real)}`
    return {
      first,
      title: formatMonth(real.year, real.month),
      booked: calendar.filter((entry) => entry.scheduled_at?.startsWith(monthKey(real)) === true)
        .length,
      room:
        weekdays.length === 0
          ? Math.ceil(daysInMonth(real) / rhythm.every_days)
          : gridRoom(rhythm, weekdays, first, first, last),
    }
  })
}

/**
 * The months that hold fewer releases than the profile's rhythm makes room
 * for (v0.104): what is left of this one, from tomorrow, and all of the next.
 *
 * A rhythm of every three days makes room for ten releases in a thirty-day
 * month; a month with six booked - planned or already out - is four short.
 * The finding says how many, and how many wait in the queue to fill them,
 * because the answer is usually one press of the layout away. A month that
 * is full, or a profile with no rhythm, says nothing. The count is in the
 * complaint: a month put away comes back when it falls further behind or
 * fills partly, which is news either way.
 */
export function rhythmGaps(
  calendar: readonly ScheduledRelease[],
  queued: number,
  rhythm:
    | Pick<Rhythm, 'every_days' | 'weekdays' | 'monthly_target' | 'overflow' | 'shortage'>
    | null
    | undefined,
  today: string,
): Finding[] {
  if (rhythm === null || rhythm === undefined) return []
  const weekdays = rhythm.weekdays ?? []
  if (weekdays.length === 0 && rhythm.every_days < 1) return []
  const now = monthOf(today)
  const found: Finding[] = []
  for (const real of [now, shiftMonth(now, 1)]) {
    const key = `${real.year}-${String(real.month).padStart(2, '0')}`
    const first = `${key}-01`
    const last = `${key}-${String(daysInMonth(real)).padStart(2, '0')}`
    // Placement starts tomorrow (layout::plan): today is already underway.
    const from = real === now ? addDays(today, 1) : first
    if (from > last) continue
    const days = daysBetween(from, last) + 1
    const room =
      weekdays.length === 0
        ? Math.ceil(days / rhythm.every_days)
        : gridRoom(rhythm, weekdays, from, first, last)
    const booked = calendar.filter(
      (entry) =>
        entry.scheduled_at !== null && entry.scheduled_at >= from && entry.scheduled_at <= last,
    ).length
    const missing = room - booked
    if (missing <= 0) continue
    found.push({
      kind: 'rhythm-gap',
      workId: '',
      title: formatMonth(real.year, real.month),
      complaint: `rhythm-gap:${key}:${missing}`,
      params: { month: formatMonth(real.year, real.month), count: missing, queued },
      to: { path: '/calendar', day: first },
    })
  }
  return found
}

/**
 * The months that hold fewer releases of a tier, or of a kind of work, than
 * the profile asks of a month (`rhythm.monthly`, v0.111): this one, whole,
 * and the next. The weeks are held to theirs the same way (`rhythm.weekly`,
 * v1.36), Monday to Sunday.
 *
 * The rhythm paces the whole output and says nothing of what it is made of:
 * a month can keep "every two days" on shorts alone. A goal is what the owner
 * holds a month to - four of the strongest tier, eight shorts - and this
 * says which one a month falls short of, and by how many. A release counts
 * by the tier it carries, which a clip, a short and an audio release take
 * from their song, and by the kind of its work; planned or already out, it
 * is in the month. The whole month is counted, the days gone by with it: a
 * goal is about the month, and what went out on the 3rd went towards it.
 *
 * The count is in the complaint, as a gap's is: a month put away comes back
 * when it falls further behind or fills partly.
 */
export function rhythmGoals(
  calendar: readonly ScheduledRelease[],
  config: Pick<ProfileConfig, 'work_kinds' | 'rhythm'>,
  today: string,
): Finding[] {
  const monthly = config.rhythm?.monthly ?? []
  const weekly = config.rhythm?.weekly ?? []
  if (monthly.length === 0 && weekly.length === 0) return []
  const choices = new Map(goalChoices(config).map((choice) => [choice.key, choice]))
  const now = monthOf(today)
  const months = [now, shiftMonth(now, 1)].map((real) => {
    const key = `${real.year}-${String(real.month).padStart(2, '0')}`
    const last = String(daysInMonth(real)).padStart(2, '0')
    return {
      goals: monthly,
      key,
      from: `${key}-01`,
      to: `${key}-${last}`,
      name: formatMonth(real.year, real.month),
      week: false,
    }
  })
  const monday = weekStart(today)
  const weeks = [monday, addDays(monday, 7)].map((from) => ({
    goals: weekly,
    key: `week-${from}`,
    from,
    to: addDays(from, 6),
    name: formatDay(from),
    week: true,
  }))
  const found: Finding[] = []
  for (const { goals, key, from, to, name: span, week } of [...weeks, ...months]) {
    const within = calendar.filter((entry) => {
      const day = entry.scheduled_at?.slice(0, 10)
      return day !== undefined && day >= from && day <= to
    })
    for (const goal of goals) {
      const held = within.filter((entry) =>
        'tier' in goal ? entry.tier === goal.tier : entry.work_kind === goal.kind,
      ).length
      const missing = goal.count - held
      if (missing <= 0) continue
      const name = goalKey(goal)
      const choice = choices.get(name)
      found.push({
        kind: 'rhythm-goal',
        workId: '',
        title: span,
        complaint: `rhythm-goal:${key}:${name}:${missing}`,
        params: {
          span,
          count: missing,
          // The profile's word for the tier or the kind; its key when the
          // profile has since lost it, said rather than left blank.
          of: choice?.label ?? name.slice(name.indexOf(':') + 1),
          // Which of the sentences says it (i18next's context).
          context: `${week ? 'week_' : ''}${'tier' in goal ? 'tier' : 'kind'}`,
        },
        to: { path: '/calendar', day: from },
      })
    }
  }
  return found
}

/**
 * The planned slots whose time has come (v0.138, FR-11 11.4): from `lead`
 * days before their day, until they close - by the one rule the backend
 * reads, which is why only open slots reach here. The day is in the
 * complaint: a slot moved to another day is news again there.
 */
export function plansDue(
  plans: readonly WorkPlan[],
  titles: ReadonlyMap<string, string>,
  lead: number,
  today: string,
): Finding[] {
  return plans
    .filter((plan) => addDays(plan.scheduled_at, -Math.max(1, lead)) <= today)
    .map((plan) => {
      const left = daysBetween(today, plan.scheduled_at)
      return {
        kind: 'work-plan-due' as const,
        workId: plan.work_id,
        title: titles.get(plan.work_id) ?? '',
        complaint: `work-plan-due:${plan.id}:${plan.scheduled_at}`,
        params: {
          day: formatDay(plan.scheduled_at),
          context: left > 0 ? 'ahead' : left === 0 ? 'today' : 'late',
          count: Math.abs(left),
        },
        to: { path: '/calendar', day: plan.scheduled_at },
      }
    })
}

/**
 * The board's lines whose day has come (v0.105): due today or before, said
 * on the board of findings until they are rubbed out or given another day.
 * The day is in the complaint, so a line put away and given a new day is
 * news again on that day.
 */
export function linesDue(notes: readonly FocusNote[], today: string): Finding[] {
  return notes
    .filter((note) => note.due_on !== null && note.due_on <= today)
    .map((note) => ({
      kind: 'line-due' as const,
      workId: note.work_id ?? '',
      title: note.body,
      complaint: `line-due:${note.id}:${note.due_on ?? ''}`,
      params: { day: formatDay(note.due_on as string) },
    }))
}

/**
 * The old works this month asks to be scored again (v1.39), a line for each kind
 * that has any left. How many are left is not in the complaint: a month put away
 * stays put away, however many of the five were done.
 */
export function scoresAgain(
  asked: readonly { kind: { key: string; label: Label }; left: number }[],
  day: string,
): Finding[] {
  return asked
    .filter(({ left }) => left > 0)
    .map(({ kind, left }) => ({
      kind: 'score-again' as const,
      workId: '',
      title: sayLabel(kind.label),
      complaint: `score-again:${day.slice(0, 7)}:${kind.key}`,
      params: { count: left },
      to: { path: `/calibration/${kind.key}` },
    }))
}
