import type { PlaylistItem, PlaylistView } from '@/lib/api/types'
import type { Finding } from '@/lib/findings'
import { formatDay } from '@/lib/format'

/*
 * What is wrong with a playlist, as the first screen says it (v0.252, ADR
 * 0147). The checks themselves are the backend's since v1.12
 * (`playlist/checks.rs`), for the bell reads them of every space.
 */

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
): Finding[] {
  const found: Finding[] = []
  for (const playlist of playlists) {
    const about = {
      workId: '',
      title: playlist.title,
      to: { path: `/playlists/${playlist.id}` },
    }
    for (const check of playlist.checks) {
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
export const UNSORTED_PATH = `/playlists/${UNSORTED}`
