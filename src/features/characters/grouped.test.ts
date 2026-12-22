import { describe, expect, it } from 'vitest'
import type { CardSummary } from '@/lib/api/types'
import { castOf } from '@/test/workspace'
import { framed } from '@/features/characters/grouped'

const people = (...ids: string[]) =>
  ids.map((id) => castOf({ id, title: id } as unknown as CardSummary))

describe('the groups on the map', () => {
  const companies = [
    { key: 'home', people: people('a', 'b', 'c') },
    { key: 'crew', people: people('d') },
    { key: 'choir', people: people('e', 'f') },
  ]
  const { spots, frames } = framed(companies, [])

  it('each hold their own characters and nobody else', () => {
    for (const [at, frame] of frames.entries()) {
      const inside = [...spots]
        .filter(
          ([, spot]) =>
            spot.x > frame.left &&
            spot.x < frame.right &&
            spot.y > frame.top &&
            spot.y < frame.bottom,
        )
        .map(([id]) => id)
      expect(inside.sort()).toEqual(companies[at]!.people.map((one) => one.card.id))
    }
  })

  it('stand apart', () => {
    for (const one of frames)
      for (const other of frames)
        if (one !== other)
          expect(
            one.right <= other.left ||
              other.right <= one.left ||
              one.bottom <= other.top ||
              other.bottom <= one.top,
          ).toBe(true)
  })
})
