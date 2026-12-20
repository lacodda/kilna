import { describe, expect, it } from 'vitest'
import i18n from '@/i18n'
import { byTopic, describePlaylist, matchesPlaylist, notIn, placeAmong } from '@/lib/playlists'
import { playlist } from '@/test/workspace'

const named = (id: string, topic: string | null = null) => playlist({ id, title: id, topic })

describe('the playlists under their topics', () => {
  it('stand where the first of each topic does, whoever comes between', () => {
    const groups = byTopic([
      named('a', 'Mood'),
      named('b'),
      named('c', 'Mood'),
      named('d', 'Use'),
      named('e'),
    ])
    expect(groups.map((group) => [group.topic, group.playlists.map((one) => one.id)])).toEqual([
      ['Mood', ['a', 'c']],
      [null, ['b', 'e']],
      ['Use', ['d']],
    ])
  })
})

describe('a playlist moved within its topic', () => {
  const all = ['a', 'b', 'c', 'd', 'e']
  const mood = ['a', 'c', 'e']

  // What is moved is a row of the topic; the index asked for is in the whole
  // order, the playlist itself gone from it.
  it.each([
    ['up past one of another topic', 'c', 0, ['c', 'a', 'b', 'd', 'e']],
    ['to the end of it', 'a', 2, ['b', 'c', 'd', 'e', 'a']],
    ['down by one', 'a', 1, ['b', 'c', 'd', 'a', 'e']],
  ])('%s stands beside the neighbour it was dropped at', (_, id, to, expected) => {
    const rest = all.filter((one) => one !== id)
    rest.splice(placeAmong(all, mood, id, to), 0, id)
    expect(rest).toEqual(expected)
  })

  it('alone in its topic stays where it is', () => {
    expect(placeAmong(all, ['c'], 'c', 0)).toBe(2)
  })
})

describe('a playlist is found', () => {
  const one = playlist({
    id: 'p',
    title: 'Night Roads',
    topic: 'By mood',
    rule: 'Slow, after dark.',
    hashtags: ['driving'],
  })

  it.each(['night', 'MOOD', 'after dark', 'driv', '  '])('by "%s"', (typed) => {
    expect(matchesPlaylist(one, typed)).toBe(true)
  })

  it('and not by what it does not say', () => {
    expect(matchesPlaylist(one, 'harbour')).toBe(false)
  })
})

describe('a playlist of everything', () => {
  it('lacks the releases that are not in it', () => {
    const item = (id: string) => ({
      release_id: id,
      work_id: id,
      title: id,
      work_kind: 'video',
      door: 'youtube',
      status: 'planned',
      day: null,
      availability: null,
    })
    const lacking = notIn({ items: [item('one')] }, [item('two'), item('one'), item('three')])
    expect(lacking.map((one) => one.release_id)).toEqual(['two', 'three'])
  })
})

describe('what a playlist is for', () => {
  it('says nothing of one that gathers by a theme, and the days of a season', () => {
    const t = i18n.getFixedT('en')
    expect(describePlaylist({ kind: 'theme', season: null }, t)).toBeUndefined()
    expect(describePlaylist({ kind: 'season', season: null }, t)).toBe('Seasonal')
    expect(describePlaylist({ kind: 'season', season: { from: '12-01', to: '02-29' } }, t)).toBe(
      'Seasonal · Dec 1 to Feb 29',
    )
  })
})
