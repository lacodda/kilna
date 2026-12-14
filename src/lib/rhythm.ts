import type { Hour, MonthlyGoal, ProfileConfig, Release, Rhythm, UsualHour } from '@/lib/api/types'
import type { Weekday } from '@/lib/api/generated/Weekday'
import { say } from '@/lib/useProfile'

/**
 * What a monthly goal counts, as one string - `tier:clip`, `kind:short`: a
 * value for a select, and a goal's name in a complaint.
 */
export function goalKey(goal: MonthlyGoal): string {
  return 'tier' in goal ? `tier:${goal.tier}` : `kind:${goal.kind}`
}

/** The goal a key names, asking for `count` a month. */
export function goalOf(key: string, count: number): MonthlyGoal {
  const name = key.slice(key.indexOf(':') + 1)
  return key.startsWith('tier:') ? { tier: name, count } : { kind: name, count }
}

/** What a goal may count in this profile: every tier a kind of work has,
 *  once each, and every kind - in the profile's own words. */
export function goalChoices(
  config: Pick<ProfileConfig, 'work_kinds'>,
): { key: string; what: 'tier' | 'kind'; label: string }[] {
  const tiers = new Map<string, string>()
  for (const kind of config.work_kinds) {
    for (const tier of kind.tiers ?? []) {
      if (!tiers.has(tier.key)) tiers.set(tier.key, say(tier.label))
    }
  }
  return [
    ...[...tiers].map(([key, label]) => ({ key: `tier:${key}`, what: 'tier' as const, label })),
    ...config.work_kinds.map((kind) => ({
      key: `kind:${kind.key}`,
      what: 'kind' as const,
      label: say(kind.label),
    })),
  ]
}

/** The days of the week in a week's order, Monday first, as the rhythm names them. */
export const WEEKDAYS: readonly Weekday[] = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']

/** The day of the week of a `YYYY-MM-DD` day, as the rhythm names it. */
export function weekdayOf(date: string): Weekday | null {
  const [year, month, day] = date.slice(0, 10).split('-').map(Number)
  if (year === undefined || month === undefined || day === undefined) return null
  const at = new Date(Date.UTC(year, month - 1, day))
  if (Number.isNaN(at.getTime())) return null
  // getUTCDay counts from Sunday; the rhythm's week starts on Monday.
  return WEEKDAYS[(at.getUTCDay() + 6) % 7] ?? null
}

/** How closely a rule says what it fits - the backend's `UsualHour::precision`:
 *  a kind and days, then a kind, then days, then a rule for everything. */
function precision(rule: UsualHour): number {
  return (rule.kind === undefined ? 0 : 2) + ((rule.days ?? []).length === 0 ? 0 : 1)
}

/**
 * The hour a work of `kind` usually goes out at on `date` (v0.182): the time of
 * the most fitting rule of the rhythm's hours, `null` when none fits. The
 * backend's `Rhythm::usual_time` answers the same, and both are held to one
 * table of cases (`usualHour.cases.json`).
 */
export function usualTime(
  rhythm: Pick<Rhythm, 'hours'> | null | undefined,
  kind: string,
  date: string,
): string | null {
  const day = weekdayOf(date)
  if (day === null) return null
  let best: UsualHour | null = null
  for (const rule of rhythm?.hours ?? []) {
    const days = rule.days ?? []
    const fits =
      (rule.kind === undefined || rule.kind === kind) && (days.length === 0 || days.includes(day))
    // The first of the most precise, as the backend takes it.
    if (fits && (best === null || precision(rule) > precision(best))) best = rule
  }
  return best?.time ?? null
}

/** Whether two rules could both be the most fitting for one release - the
 *  backend's `UsualHour::clashes_with`, which a profile is refused for. */
export function clashes(a: UsualHour, b: UsualHour): boolean {
  const aDays = a.days ?? []
  const bDays = b.days ?? []
  return (
    a.kind === b.kind &&
    (aDays.length === 0) === (bDays.length === 0) &&
    (aDays.length === 0 || aDays.some((day) => bDays.includes(day)))
  )
}

/**
 * The hour a release of a work of `kind` goes out at - the backend's
 * `release::hour_of`: its own, else, while it is planned for a day, the usual
 * hour of its kind on that day; the zone is the release's, else the rhythm's.
 * What a row read from the backend already carries as `hour`; this is for the
 * places that build one themselves.
 */
export function hourOf(
  release: Pick<Release, 'scheduled_at' | 'scheduled_time' | 'time_zone' | 'status'>,
  kind: string,
  rhythm: Pick<Rhythm, 'hours' | 'timezone'> | null | undefined,
): Hour | null {
  const time_zone = release.time_zone ?? rhythm?.timezone ?? null
  if (release.scheduled_time !== null) {
    return { time: release.scheduled_time, time_zone, usual: false }
  }
  if (release.status === 'released' || release.scheduled_at === null) return null
  const time = usualTime(rhythm, kind, release.scheduled_at)
  return time === null ? null : { time, time_zone, usual: true }
}
