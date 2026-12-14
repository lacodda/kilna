import { describe, expect, it } from 'vitest'
import type { ReleaseKind } from '@/lib/api/types'
import { studio } from '@/test/workspace'
import { linkFits, readLink } from './releaseLink'
import table from './releaseLink.cases.json'

const doorsOf = (kind: string): ReleaseKind[] =>
  studio().profile.config.work_kinds.find((entry) => entry.key === kind)?.release_kinds ?? []

const door = (key: string, links: string[]): ReleaseKind => ({
  key,
  label: key,
  requires: [],
  links,
})

describe('the cases the backend is held to as well', () => {
  it('holds a link against its place', () => {
    for (const set of table.fits) {
      for (const { url, fits } of set.cases) {
        expect(linkFits(url, set.links), `${url} against ${set.links.join(', ')}`).toBe(fits)
      }
    }
  })

  it('names the door a link went out through, or none', () => {
    for (const set of table.doors) {
      const doors = set.doors.map(({ key, links }) => door(key, links))
      for (const { url, door: expected } of set.cases) {
        expect(readLink(url, doors).kind, url).toBe(expected)
      }
    }
  })
})

describe('readLink, where it went', () => {
  it("tells an audio release's upload from its streaming page by the shipped patterns", () => {
    const audio = doorsOf('audio')
    expect(readLink('https://www.youtube.com/watch?v=abc', audio).kind).toBe('youtube')
    expect(readLink('https://youtu.be/abc', audio).kind).toBe('youtube')
    expect(readLink('youtu.be/abc', audio).kind).toBe('youtube')
    expect(readLink('https://open.spotify.com/track/1', audio).kind).toBe('streaming')
    // A longer host is a closer match: YouTube Music is a streaming page.
    expect(readLink('https://music.youtube.com/watch?v=abc', audio).kind).toBe('streaming')
  })

  it('says nothing when two shipped doors match equally well', () => {
    // A premiere and an upload are both a watch page.
    expect(readLink('https://www.youtube.com/watch?v=abc', doorsOf('video')).kind).toBeNull()
  })

  it('reads nothing from what is not a web link', () => {
    expect(readLink('file:///C:/video.mp4', doorsOf('audio'))).toEqual({ kind: null, day: null })
    expect(readLink('two words', doorsOf('audio'))).toEqual({ kind: null, day: null })
  })
})

describe('readLink, when it went', () => {
  it('reads a day the path carries, in either spelling', () => {
    expect(readLink('https://blog.example/2026/10/14/the-post', []).day).toBe('2026-10-14')
    expect(readLink('https://example.com/posts/2026-10-14-the-post', []).day).toBe('2026-10-14')
  })

  it('reads no day where there is none, or where the numbers are no day', () => {
    expect(readLink('https://youtu.be/abc', []).day).toBeNull()
    expect(readLink('https://example.com/2026/02/31/no', []).day).toBeNull()
    expect(readLink('https://example.com/item/20261014', []).day).toBeNull()
  })
})
