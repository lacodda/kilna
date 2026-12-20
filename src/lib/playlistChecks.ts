import type { PlaylistItem, PlaylistSeason, PlaylistView, ProfileConfig } from '@/lib/api/types'
import type { Finding } from '@/lib/findings'
import { formatDay } from '@/lib/format'
import { addDays, daysInMonth } from '@/lib/month'

/*
 * What is wrong with a playlist, read off what is in it (v0.252, ADR 0147).
 *
 * Worked out once for the three places that say it: the mark on its row, the
 * line over its releases and the finding on the first screen. Nothing is
 * stored: a check leaves the moment its playlist is put right.
 */

/** How long a playlist may stand empty before it is worth saying: one just
 *  made is empty because it was just made. */
const EMPTY_AFTER_DAYS = 14
/** How long before its season a playlist is said to be due on the channel's
 *  page, and how long after it, to be off it. */
const SEASON_LEAD_DAYS = 7
const SEASON_AFTER_DAYS = 14

/** Where a seasonal playlist stands against a day of the year. */
export interface SeasonPhase {
  phase: 'soon' | 'on' | 'over'
  /** The first day of the season, or the last one once it is over. */
  day: string
}

export type PlaylistCheck =
  /** Releases in it that nobody can open any more, and how many are left to
   *  watch. */
  | { kind: 'closed'; items: PlaylistItem[]; left: number }
  /** Excerpts in it - shorts - that are watched in a feed of their own. */
  | { kind: 'short'; items: PlaylistItem[] }
  /** Nothing in it, for longer than it takes to fill one. */
  | { kind: 'empty' }
  /** Its season is near, has come, or has just gone. */
  | ({ kind: 'season' } & SeasonPhase)

/** Whether nobody but its owner can open a release any more. One left to
 *  those who have the link plays from a playlist like any other. */
const isShut = (item: PlaylistItem): boolean =>
  item.status === 'released' && item.availability !== null && item.availability.state !== 'unlisted'

/** A day of the year in a year: the 29th of February is the 28th in most. */
function dayIn(year: number, day: string): string {
  const month = Number(day.slice(0, 2))
  const last = daysInMonth({ year, month })
  const at = Math.min(Number(day.slice(3)), last)
  return `${String(year)}-${day.slice(0, 2)}-${String(at).padStart(2, '0')}`
}

/** Where a season stands on `today`, or null on the days it is nobody's
 *  business. A season that has come, or is about to, is said over one that
 *  has gone. */
export function seasonPhase(season: PlaylistSeason, today: string): SeasonPhase | null {
  const year = Number(today.slice(0, 4))
  let over: SeasonPhase | null = null
  for (const at of [year - 1, year, year + 1]) {
    const from = dayIn(at, season.from)
    const to = dayIn(season.to < season.from ? at + 1 : at, season.to)
    if (from <= today && today <= to) return { phase: 'on', day: from }
    if (addDays(from, -SEASON_LEAD_DAYS) <= today && today < from) {
      return { phase: 'soon', day: from }
    }
    if (to < today && today <= addDays(to, SEASON_AFTER_DAYS)) over = { phase: 'over', day: to }
  }
  return over
}

/** What there is to put right about a playlist: nothing for one set aside,
 *  which is out of use as it stands. */
export function checksOf(
  playlist: PlaylistView,
  config: Pick<ProfileConfig, 'work_kinds'>,
  today: string,
): PlaylistCheck[] {
  if (playlist.aside) return []
  const found: PlaylistCheck[] = []
  const { items, created_at: made } = playlist

  const shut = items.filter(isShut)
  if (shut.length > 0) {
    const out = items.filter((item) => item.status === 'released')
    found.push({ kind: 'closed', items: shut, left: out.length - shut.length })
  }
  const excerpts = new Set(
    config.work_kinds.filter((kind) => kind.excerpt === true).map((kind) => kind.key),
  )
  const shorts = items.filter((item) => excerpts.has(item.work_kind))
  if (shorts.length > 0) found.push({ kind: 'short', items: shorts })

  const phase =
    playlist.kind === 'season' && playlist.season !== null
      ? seasonPhase(playlist.season, today)
      : null
  // Gone before the playlist was made, a season was never on the page.
  if (phase !== null && !(phase.phase === 'over' && phase.day < made.slice(0, 10))) {
    found.push({ kind: 'season', ...phase })
  }
  const due = phase !== null && phase.phase !== 'over'
  if (items.length === 0 && (due || addDays(made.slice(0, 10), EMPTY_AFTER_DAYS) <= today)) {
    found.push({ kind: 'empty' })
  }
  return found
}

/**
 * The checks of every playlist as findings for the first screen, and the
 * releases that went out and were sorted into none.
 *
 * Those are one finding, however many: they are answered in one place, the
 * list of what is left to sort. The newest of them is in its complaint, so a
 * line put away comes back with the next release nobody sorted.
 */
export function playlistFindings(
  playlists: readonly PlaylistView[],
  unsorted: readonly PlaylistItem[],
  config: Pick<ProfileConfig, 'work_kinds'>,
  today: string,
): Finding[] {
  const found: Finding[] = []
  for (const playlist of playlists) {
    const about = {
      workId: '',
      title: playlist.title,
      to: { path: `/playlists/${playlist.id}` },
    }
    for (const check of checksOf(playlist, config, today)) {
      switch (check.kind) {
        case 'closed':
        case 'short':
          found.push({
            ...about,
            kind: `playlist-${check.kind}`,
            complaint: `playlist-${check.kind}:${playlist.id}:${check.items.length}`,
            params: {
              count: check.items.length,
              ...(check.kind === 'closed' ? { left: check.left } : {}),
            },
          })
          break
        case 'season':
          found.push({
            ...about,
            kind: 'playlist-season',
            complaint: `playlist-season:${playlist.id}:${check.phase === 'over' ? 'over' : 'on'}:${check.day}`,
            params: { context: check.phase, day: formatDay(check.day) },
          })
          break
        case 'empty':
          found.push({
            ...about,
            kind: 'playlist-empty',
            complaint: `playlist-empty:${playlist.id}`,
          })
      }
    }
  }
  const [newest, ...others] = unsorted.filter((item) => item.status === 'released')
  if (newest !== undefined) {
    found.push({
      kind: 'playlist-none',
      workId: '',
      title: newest.title,
      complaint: `playlist-none:${newest.release_id}`,
      params: { count: others.length + 1 },
      to: { path: UNSORTED_PATH },
    })
  }
  return found
}

/** Where the releases no playlist by subject holds are sorted. */
export const UNSORTED = 'unsorted'
const UNSORTED_PATH = `/playlists/${UNSORTED}`
