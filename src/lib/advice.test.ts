import { describe, expect, it } from 'vitest'
import { advised } from '@/lib/advice'
import { mergeRows } from '@/lib/merge'

const NEW = '[Verse 1]\nThe lamp is low, love\nNobody rows home\n\n[Chorus]\nBurn on\nBurn low'
const OLD = '[Verse 1]\nThe lamp is out\nNobody comes home\n\n[Chorus]\nBurn up\nBurn out'
const names = { a: 'v5', b: 'v4' }

const picks = (review: string) => {
  const rows = mergeRows(NEW, OLD)
  return [...advised(rows, review, names)].map(([index, side]) => {
    const row = rows[index]!
    return row.kind === 'differ' && side !== 'both' ? row[side][0] : null
  })
}

describe('what a comparison says to take', () => {
  it('is the lines quoted under the version they are better in', () => {
    expect(
      picks(
        '**Verdict.** v5 holds, v4 sings.\n\n### Better in v5\n> the lamp is low - love\nWhy.\n\n' +
          '### Лучше в v4\n> v4: Nobody comes home\nWhy.\n\n### Weak in both\n> Burn on\nWhy.',
      ),
    ).toEqual(['The lamp is low, love', 'Nobody comes home'])
  })

  it('is a whole part the table takes from one of them, but for a line quoted', () => {
    expect(
      picks(
        '### Better in v5\n> Burn low\n\n| Section | Take from | Why |\n| --- | --- | --- |\n' +
          '| [Chorus] | v4 | sings |\n| Verse 1 | v5 and v4 | either |',
      ),
    ).toEqual(['Burn up', 'Burn low'])
  })

  it('is nothing where the review says nothing of a line, or names another version', () => {
    expect(picks('The first is better.\n\n### Better in v50\n> Burn on')).toEqual([])
  })
})
