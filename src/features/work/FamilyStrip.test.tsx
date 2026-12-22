import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { screen, within } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A song and what is made from it, beside the tabs of each of them (v0.246,
 * v1.0). In the fake studio "Paper Lanterns" goes out as a clip and as an
 * audio release.
 */

let workspace: Studio
let covers: [string, string][]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  covers = [
    [IDS.video, 'C:/studio/files/clip.png'],
    [IDS.audio, 'C:/studio/files/audio.png'],
  ]
  mockBackend({
    ...answersFor(workspace),
    list_covers: () => covers,
  })
})

afterEach(() => {
  vi.useRealTimers()
})

const strip = () => screen.queryByRole('navigation', { name: en.publications.family })

async function open(path: string) {
  const { client } = renderApp(path)
  await settled(client)
  await screen.findByRole('navigation', { name: en.card.tabs })
  await settled(client)
}

const FAMILY = [IDS.song, IDS.video, IDS.audio]
/** Every work of the row, by the end of its address; the open one has none. */
const members = () =>
  within(strip()!)
    .getAllByRole('link')
    .map((link) => link.getAttribute('href')?.replace('/works/', '') ?? 'open')

describe('the family of a song beside the tabs', () => {
  it.each(FAMILY)(
    'is one row on every card of it, the open work leading nowhere (%s)',
    async (id) => {
      await open(`/works/${id}/overview`)
      expect(members()).toEqual(FAMILY.map((one) => (one === id ? 'open' : one)))

      const here = within(strip()!).getByRole('link', { current: true })
      expect(here).toHaveAttribute('aria-disabled', 'true')
    },
  )

  it('names each by its title and its kind, and shows its cover', async () => {
    await open(`/works/${IDS.song}/score`)
    const clip = within(strip()!).getAllByRole('link')[1]!
    expect(clip).toHaveAccessibleName(/^Paper Lanterns \(clip\) · /)
    expect(clip.querySelector('img')).not.toBeNull()
  })

  it('stands the glyph of its kind for a work with no picture', async () => {
    covers = covers.slice(0, 1)
    await open(`/works/${IDS.song}/score`)
    const [song, clip, audio] = within(strip()!).getAllByRole('link')
    expect(song!.querySelector('svg.lucide-music')).not.toBeNull()
    expect(clip!.querySelector('img')).not.toBeNull()
    expect(audio!.querySelector('svg.lucide-disc')).not.toBeNull()
  })

  it('is not drawn for a work nothing is made from', async () => {
    await open(`/works/${IDS.draft}/overview`)
    expect(strip()).toBeNull()
  })
})
