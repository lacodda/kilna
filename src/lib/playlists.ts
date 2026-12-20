import type { TFunction } from 'i18next'
import type {
  Playlist,
  PlaylistItem,
  PlaylistKind,
  PlaylistOrder,
  PlaylistSeason,
  PlaylistView,
  ProfileConfig,
} from '@/lib/api/types'
import { formatDayOfYear } from '@/lib/format'

/*
 * What the list of playlists, an open one and the choice on a release's card
 * read of them, worked out once (v0.251, ADR 0146).
 */

export const PLAYLIST_KINDS: readonly PlaylistKind[] = ['theme', 'season', 'everything', 'start']
export const PLAYLIST_ORDERS: readonly PlaylistOrder[] = ['oldest', 'newest', 'hand']

/** Whether the craft has a door whose releases stand in playlists. */
export function hasPlaylists(config: ProfileConfig): boolean {
  return config.work_kinds.some((kind) =>
    (kind.release_kinds ?? []).some((door) =>
      (door.fields ?? []).some((field) => field.type === 'playlists'),
    ),
  )
}

/** The playlists of one topic, or the ones that name none. */
export interface TopicGroup<T> {
  topic: string | null
  playlists: T[]
}

/** The playlists under their topics, a topic standing where its first one
 *  does. */
export function byTopic<T extends Pick<Playlist, 'topic'>>(playlists: readonly T[]) {
  const groups = new Map<string | null, TopicGroup<T>>()
  for (const playlist of playlists) {
    const group = groups.get(playlist.topic) ?? { topic: playlist.topic, playlists: [] }
    group.playlists.push(playlist)
    groups.set(playlist.topic, group)
  }
  return [...groups.values()]
}

/**
 * Where a playlist put at `to` of its topic stands among all the ones kept.
 *
 * They are one order in the space, drawn a topic at a time: what a person
 * moves is a row of its topic, and the place meant is beside the neighbour it
 * was dropped at.
 */
export function placeAmong(
  all: readonly string[],
  group: readonly string[],
  id: string,
  to: number,
): number {
  const rest = all.filter((one) => one !== id)
  const near = group.filter((one) => one !== id)
  const after = near[to]
  if (after !== undefined) return rest.indexOf(after)
  const before = near.at(-1)
  return before === undefined ? all.indexOf(id) : rest.indexOf(before) + 1
}

/** Whether a playlist is found by what was typed: its name, its topic, what
 *  goes in it, its hashtags. */
export function matchesPlaylist(
  playlist: Pick<Playlist, 'title' | 'topic' | 'rule' | 'hashtags'>,
  typed: string,
): boolean {
  const needle = typed.trim().toLowerCase()
  return [playlist.title, playlist.topic ?? '', playlist.rule ?? '', ...playlist.hashtags].some(
    (one) => one.toLowerCase().includes(needle),
  )
}

/** The releases a playlist does not hold yet, in the order they were given. */
export function notIn(
  playlist: Pick<PlaylistView, 'items'>,
  releases: readonly PlaylistItem[],
): PlaylistItem[] {
  const held = new Set(playlist.items.map((item) => item.release_id))
  return releases.filter((release) => !held.has(release.release_id))
}

/** The playlists a release stands in, among the ones still kept. */
export function holding(playlists: readonly PlaylistView[], releaseId: string): PlaylistView[] {
  return playlists.filter(
    (playlist) => !playlist.aside && playlist.items.some((item) => item.release_id === releaseId),
  )
}

/** Whether every one of these releases stands in a playlist. */
export function holdsAll(
  playlist: Pick<PlaylistView, 'items'>,
  releaseIds: readonly string[],
): boolean {
  const held = new Set(playlist.items.map((item) => item.release_id))
  return releaseIds.length > 0 && releaseIds.every((id) => held.has(id))
}

/** A season in words: "Dec 1 to Feb 28". */
export const saySeason = (season: PlaylistSeason, t: TFunction): string =>
  t('playlists.seasonRuns', {
    from: formatDayOfYear(season.from),
    to: formatDayOfYear(season.to),
  })

/** What a playlist is for, in a line under its name: nothing for one that
 *  gathers by a subject, which most do. */
export function describePlaylist(
  playlist: Pick<Playlist, 'kind' | 'season'>,
  t: TFunction,
): string | undefined {
  if (playlist.kind === 'theme') return undefined
  const kind = t(`playlists.kinds.${playlist.kind}`)
  return playlist.kind === 'season' && playlist.season !== null
    ? `${kind} · ${saySeason(playlist.season, t)}`
    : kind
}

/** How many days a month of the year can have: a season may end on the 29th
 *  of February. */
export const daysOfMonth = (month: number): number => new Date(2024, month, 0).getDate()
