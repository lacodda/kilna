import type { Plugin, ProfileConfig, ScheduledRelease } from '@/lib/api/types'
import { inPeriod, type Period } from '@/lib/calendarPeriod'
import { refusedAs } from '@/lib/errors'
import { vocabularyOf } from '@/lib/useProfile'

// The plugins releases go out through (v0.224, ADR 0124), as the screens
// that act on many releases at once read them (v0.226).

/** A plugin a door of the profile goes out through, here and able to run. */
export interface Publisher {
  executable: string
  /** The platform, as the plugin names it. */
  service: string
  /** What it answers beyond `publish`. */
  offers: readonly string[]
}

/** The plugin a release's door goes out through, or null for one put out by
 *  hand. */
export function publisherOf(config: ProfileConfig, release: ScheduledRelease): string | null {
  const door = vocabularyOf(config, release.work_kind).release_kinds.find(
    (one) => one.key === release.kind,
  )
  return door?.publisher ?? null
}

/**
 * The plugins the profile's doors name that are on this machine, put
 * releases out and can run now - each once, in the order its first door
 * comes. A door naming a plugin that is missing is said where its release's
 * button would be, not here.
 */
export function publishersOf(config: ProfileConfig, plugins: readonly Plugin[]): Publisher[] {
  const named = new Set<string>()
  for (const kind of config.work_kinds) {
    for (const door of kind.release_kinds ?? []) {
      if (door.publisher != null) named.add(door.publisher)
    }
  }
  const found: Publisher[] = []
  for (const executable of named) {
    const plugin = plugins.find((one) => one.executable === executable)
    const publish = plugin?.manifest?.publish
    if (plugin === undefined || publish == null || !plugin.usable || !plugin.enabled) continue
    found.push({ executable, service: publish.service, offers: publish.offers ?? [] })
  }
  return found
}

/**
 * What a queue through `executable` takes of the period on screen: the
 * releases still planned from today on, whose door goes out through it and
 * that nobody handed to the platform yet - one with its link kept is booked
 * there already. In the order they go out, so the nearest is booked first
 * when the platform's allowance runs out partway.
 */
export function queueOf(
  slots: readonly ScheduledRelease[],
  period: Period,
  today: string,
  executable: string,
  config: ProfileConfig,
): ScheduledRelease[] {
  return slots
    .filter(
      (entry) =>
        entry.status === 'planned' &&
        entry.scheduled_at !== null &&
        entry.scheduled_at.slice(0, 10) >= today &&
        inPeriod(entry.scheduled_at, period) &&
        (entry.url ?? '') === '' &&
        publisherOf(config, entry) === executable,
    )
    .sort((a, b) =>
      `${a.scheduled_at ?? ''} ${a.scheduled_time ?? ''}`.localeCompare(
        `${b.scheduled_at ?? ''} ${b.scheduled_time ?? ''}`,
      ),
    )
}

/** The refusals a plugin's stop is said as (v0.226): the platform's
 *  allowance is spent for now, or the space is not signed in. */
const STOPS = ['plugin.quotaSpent', 'plugin.signedOut'] as const

/**
 * What a plugin said when it stopped for a reason a release can go round by
 * hand, or null for any other failure - one that is the release's own, or a
 * run stopped by the person.
 */
export function stoppedBy(cause: unknown): string | null {
  for (const code of STOPS) {
    const params = refusedAs(cause, code)
    if (params !== null) return typeof params.message === 'string' ? params.message : ''
  }
  return null
}
