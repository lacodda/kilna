import { describe, expect, it } from 'vitest'
import type { PlaylistApart, PlaylistItem } from '@/lib/api/types'
import {
  channelFindings,
  channelId,
  channelOf,
  costOf,
  effectsOf,
  goes,
  goesWithAll,
  partsOf,
  settledOf,
  settlesAny,
} from './channelApart'

const item = (id: string) => ({ release_id: id, title: id }) as PlaylistItem
const page = { id: 'PLn', url: 'https://video.example/list/PLn', title: 'Roads' }
const both: PlaylistApart = {
  playlist_id: 'night',
  title: 'Night Roads',
  page,
  words: { title_here: 'Night Roads', title_there: 'Roads', text_here: '', text_there: '' },
  here: [item('one'), item('two')],
  there: [item('three')],
  moves: 4,
  unknown: 1,
  waiting: 2,
}
const only: PlaylistApart = {
  title: 'First Light',
  here: [],
  there: [],
  moves: 0,
  unknown: 0,
  waiting: 0,
}
const here: PlaylistApart = { ...only, playlist_id: 'first', here: [item('one')] }
const there: PlaylistApart = { ...only, page, there: [item('one')] }
const prices = { make: 50, change: 50, add: 50, remove: 50, move: 50 }
const all = () => true

describe('the differences of a playlist', () => {
  it('are settled apart, and one only one side has is settled whole', () => {
    expect(partsOf(both)).toEqual(['words', 'here', 'there', 'order'])
    expect(partsOf({ ...both, words: undefined, moves: 0 } as unknown as PlaylistApart)).toEqual([
      'here',
      'there',
    ])
    expect(partsOf(here)).toEqual([])
    expect(settledOf(both, (part) => part !== 'there')).toEqual({
      playlist_id: 'night',
      page: 'PLn',
      words: true,
      here: true,
      there: false,
      order: true,
    })
    expect(settledOf(there, () => false)).toMatchObject({ page: 'PLn', words: true, there: true })
    expect(settlesAny(settledOf(both, () => false))).toBe(false)
  })

  it('say what each way does to the side it changes', () => {
    const asked = settledOf(both, all)
    expect(effectsOf(both, asked, 'push')).toEqual([
      { kind: 'words' },
      { kind: 'in', count: 2 },
      { kind: 'out', count: 1 },
      { kind: 'moves', count: 4 },
    ])
    expect(effectsOf(both, asked, 'take')).toEqual([
      { kind: 'words' },
      { kind: 'in', count: 1 },
      { kind: 'out', count: 2 },
      { kind: 'order' },
    ])
    expect(effectsOf(here, settledOf(here, all), 'push')).toEqual([{ kind: 'make', count: 1 }])
    expect(effectsOf(there, settledOf(there, all), 'take')).toEqual([{ kind: 'adopt', count: 1 }])
  })

  it('cost what their changes cost there', () => {
    expect(costOf(both, settledOf(both, all), prices)).toBe(50 * (1 + 2 + 1 + 4))
    expect(
      costOf(
        both,
        settledOf(both, (part) => part === 'here'),
        prices,
      ),
    ).toBe(100)
    expect(costOf(here, settledOf(here, all), prices)).toBe(100)
    expect(costOf(there, settledOf(there, all), prices)).toBe(0)
    expect(costOf(both, settledOf(both, all), {})).toBe(0)
  })

  it('go the ways there are', () => {
    expect([goes(here, 'push'), goes(here, 'take')]).toEqual([true, false])
    expect([goes(there, 'push'), goes(there, 'take')]).toEqual([false, true])
    expect(goesWithAll(here, 'push')).toBe(true)
    // Nothing of it is on the channel yet: it would be made empty there.
    expect(goesWithAll({ ...here, here: [] }, 'push')).toBe(false)
  })
})

it('a channel has a place among the playlists', () => {
  expect(channelOf(channelId('kilna-plugin-test'))).toBe('kilna-plugin-test')
  expect(channelOf('0b5c')).toBeNull()
  expect(channelOf(undefined)).toBeNull()
})

it('a channel that differs is one line on the first screen, until it does not', () => {
  const channel = { plugin: 'kilna-plugin-test', read_at: '', same: 2, prices: {} }
  const publishers = [{ executable: 'kilna-plugin-test', service: 'Demo', offers: [] }]
  expect(channelFindings([{ ...channel, apart: [both, here] }], publishers)).toEqual([
    {
      kind: 'playlist-channel',
      workId: '',
      title: 'Demo',
      complaint: 'playlist-channel:kilna-plugin-test:2',
      params: { count: 2 },
      to: { path: '/playlists/channel:kilna-plugin-test' },
    },
  ])
  expect(channelFindings([{ ...channel, apart: [] }], publishers)).toEqual([])
  // Its plugin is gone: there is nothing to settle it with.
  expect(channelFindings([{ ...channel, apart: [both] }], [])).toEqual([])
})
