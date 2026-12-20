import { describe, expect, it } from 'vitest'
import type { PlaylistItem, PlaylistView, ProfileConfig } from '@/lib/api/types'
import { checksOf, playlistFindings, seasonPhase } from '@/lib/playlistChecks'
import { playlist } from '@/test/workspace'

/*
 * What is wrong with a playlist (v0.252, ADR 0147), and what of it reaches
 * the first screen.
 */

const TODAY = '2026-12-10'

const CONFIG: Pick<ProfileConfig, 'work_kinds'> = {
  work_kinds: [
    { key: 'video', label: 'Video', axes: [], tiers: [] },
    { key: 'short', label: 'Short', axes: [], tiers: [], excerpt: true },
  ],
}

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

const shut = (state: 'private' | 'deleted' | 'unlisted'): Partial<PlaylistItem> => ({
  availability: { state, since: '2026-12-01' },
})

const one = (over: Partial<PlaylistView> = {}): PlaylistView =>
  playlist({ id: 'pl', title: 'Night Roads', created_at: '2026-01-05T10:00:00Z', ...over })

const kinds = (over: Partial<PlaylistView>) =>
  checksOf(one(over), CONFIG, TODAY).map((check) => check.kind)

describe('a season against a day', () => {
  const winter = { from: '12-01', to: '02-29' }

  it.each([
    ['2026-11-23', null],
    ['2026-11-24', { phase: 'soon', day: '2026-12-01' }],
    ['2026-12-01', { phase: 'on', day: '2026-12-01' }],
    // Over the new year it is the season that began in the old one, and the
    // 29th of a February without one is its last day.
    ['2027-02-28', { phase: 'on', day: '2026-12-01' }],
    ['2027-03-01', { phase: 'over', day: '2027-02-28' }],
    ['2027-03-14', { phase: 'over', day: '2027-02-28' }],
    ['2027-03-15', null],
    ['2028-02-29', { phase: 'on', day: '2027-12-01' }],
  ])('on %s', (day, phase) => {
    expect(seasonPhase(winter, day)).toEqual(phase)
  })

  it('that comes again says the one ahead over the one gone', () => {
    // All the year but ten days: both ends are near at once.
    expect(seasonPhase({ from: '07-11', to: '06-30' }, '2026-07-06')).toEqual({
      phase: 'soon',
      day: '2026-07-11',
    })
  })
})

describe('the checks of a playlist', () => {
  it('count what nobody can open, and what is left to watch', () => {
    const items = [
      item('a', shut('private')),
      item('b', shut('deleted')),
      // Plays from a playlist like any other.
      item('c', shut('unlisted')),
      item('d'),
      item('e', { status: 'planned', day: '2026-12-20' }),
    ]
    expect(checksOf(one({ items }), CONFIG, TODAY)).toEqual([
      { kind: 'closed', items: [items[0], items[1]], left: 2 },
    ])
  })

  it('name the shorts', () => {
    const items = [item('a'), item('b', { work_kind: 'short' })]
    expect(checksOf(one({ items }), CONFIG, TODAY)).toEqual([{ kind: 'short', items: [items[1]] }])
  })

  it('leave one just made its time to be filled, unless its season has come', () => {
    expect(kinds({ created_at: '2026-11-27T10:00:00Z' })).toEqual([])
    expect(kinds({ created_at: '2026-11-26T10:00:00Z' })).toEqual(['empty'])
    const season = { kind: 'season' as const, season: { from: '12-01', to: '02-28' } }
    expect(kinds({ created_at: '2026-12-09T10:00:00Z', ...season })).toEqual(['season', 'empty'])
  })

  it('are silent about a season that ended before the playlist was made', () => {
    const season = { kind: 'season' as const, season: { from: '09-01', to: '11-30' } }
    const items = [item('a')]
    expect(kinds({ items, ...season })).toEqual(['season'])
    expect(kinds({ items, ...season, created_at: '2026-12-05T10:00:00Z' })).toEqual([])
  })

  it('are none for one set aside, or for a season kept on a playlist of another kind', () => {
    expect(kinds({ aside: true, items: [item('a', shut('private'))] })).toEqual([])
    expect(kinds({ items: [item('a')], season: { from: '12-01', to: '02-28' } })).toEqual([])
  })
})

describe('on the first screen', () => {
  it('each leads to its playlist, under a complaint of its own', () => {
    const found = playlistFindings(
      [
        one({
          kind: 'season',
          season: { from: '12-01', to: '02-28' },
          items: [item('a', shut('private')), item('b')],
        }),
      ],
      [],
      CONFIG,
      TODAY,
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
    const at = (day: string) =>
      playlistFindings(
        [one({ kind: 'season', season: { from: '12-12', to: '12-20' }, items: [item('a')] })],
        [],
        CONFIG,
        day,
      ).map((finding) => finding.complaint)
    expect(at('2026-12-10')).toEqual(at('2026-12-15'))
    expect(at('2026-12-21')).not.toEqual(at('2026-12-15'))
  })

  it('the releases in no playlist are one line, the ones still to go left out of it', () => {
    const found = playlistFindings(
      [],
      [item('new'), item('old'), item('ahead', { status: 'planned' })],
      CONFIG,
      TODAY,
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
