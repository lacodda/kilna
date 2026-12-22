import { describe, expect, it } from 'vitest'
import type { PlaylistItem, PlaylistView } from '@/lib/api/types'
import { playlistFindings } from '@/lib/playlistChecks'
import { playlist } from '@/test/workspace'

/*
 * What of a playlist's checks reaches the first screen (v0.252, ADR 0147).
 */

const item = (id: string, over: Partial<PlaylistItem> = {}): PlaylistItem => ({
  release_id: id,
  work_id: `w-${id}`,
  title: `Song ${id}`,
  work_kind: 'video',
  door: 'youtube',
  status: 'released',
  day: '2026-11-01',
  availability: null,
  ...over,
})

const one = (...checks: PlaylistView['checks']): PlaylistView =>
  playlist({ id: 'pl', title: 'Night Roads', checks })

describe('on the first screen', () => {
  it('each leads to its playlist, under a complaint of its own', () => {
    const found = playlistFindings(
      [
        one(
          { kind: 'closed', items: [item('a')], left: 1 },
          { kind: 'season', phase: 'on', day: '2026-12-01' },
        ),
      ],
      [],
    )
    expect(found.map(({ kind, complaint, to }) => ({ kind, complaint, to }))).toEqual([
      {
        kind: 'playlist-closed',
        complaint: 'playlist-closed:pl:1',
        to: { path: '/playlists/pl' },
      },
      {
        kind: 'playlist-season',
        complaint: 'playlist-season:pl:on:2026-12-01',
        to: { path: '/playlists/pl' },
      },
    ])
    expect(found[0]!.params).toEqual({ count: 1, left: 1 })
  })

  it('the season put away before it came is not said again once it has', () => {
    const at = (phase: 'soon' | 'on' | 'over', day: string) =>
      playlistFindings([one({ kind: 'season', phase, day })], []).map(
        (finding) => finding.complaint,
      )
    expect(at('soon', '2026-12-12')).toEqual(at('on', '2026-12-12'))
    expect(at('over', '2026-12-20')).not.toEqual(at('on', '2026-12-12'))
  })

  it('the releases in no playlist are one line, the ones still to go left out of it', () => {
    const found = playlistFindings(
      [],
      [item('new'), item('old'), item('ahead', { status: 'planned' })],
    )
    expect(found).toHaveLength(1)
    expect(found[0]).toMatchObject({
      kind: 'playlist-none',
      complaint: 'playlist-none:new',
      params: { count: 2 },
      to: { path: '/playlists/unsorted' },
    })
  })
})
