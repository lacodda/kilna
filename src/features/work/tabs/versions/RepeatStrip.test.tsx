import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { TextCheck } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The words a text leans on, walked through while it is read (v1.38).
 */

const LYRIC = 'Water under the gate\nNothing here\nWater over the wall'

function checkOf(text: string): TextCheck {
  const first = text.indexOf('Water')
  const second = text.indexOf('Water', first + 1)
  return {
    repeats: [{ stem: 'water', word: 'Water', count: 2 }],
    terms: [],
    marks: [first, second].map((start) => ({ start, end: start + 5, repeat: 0 })),
    stress: [],
    accents: [],
    gathered: [],
    syllables: [],
    phrases: [],
    unknown: [],
  }
}

beforeEach(() => {
  const place = studio()
  place.versions.find((version) => version.id === IDS.lyrics)!.body = LYRIC
  mockBackend(answersFor(place)).answer('check_text', ({ text }) => checkOf(text as string))
})

describe('the repeated words of a text being read', () => {
  it('are marked once asked for, and a press walks from place to place', async () => {
    const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.lyrics}`)
    await settled(client)
    const main = await screen.findByRole('main')
    const marked = () => within(main).queryAllByText('Water', { selector: 'mark' })
    const check = await within(main).findByRole('button', { name: `${en.versions.repeats} 1` })
    expect(marked()).toHaveLength(0)

    fireEvent.click(check)
    expect(marked()).toHaveLength(2)

    const at = (place: number) =>
      en.versions.placeOf.replace('{{place}}', String(place)).replace('{{count}}', '2')
    const chip = within(main).getByRole('button', { name: 'Water ×2' })
    fireEvent.click(chip)
    expect(within(main).getByText(at(1))).toBeInTheDocument()
    expect(marked()[0]).toHaveClass('outline')
    expect(marked()[1]).not.toHaveClass('outline')

    const next = within(main).getByRole('button', { name: en.versions.nextPlace })
    fireEvent.click(next)
    expect(within(main).getByText(at(2))).toBeInTheDocument()
    expect(marked()[1]).toHaveClass('outline')
    // Past the last, the first again.
    fireEvent.click(next)
    expect(within(main).getByText(at(1))).toBeInTheDocument()

    // The chip that began the walk ends it.
    fireEvent.click(chip)
    expect(within(main).queryByText(at(1))).toBeNull()
  })
})
