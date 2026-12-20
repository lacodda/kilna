import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { screen, within } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The covers of what a song goes out as, beside the song's tabs (v0.246). In
 * the fake studio "Paper Lanterns" goes out as a clip and as an audio release.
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

const strip = () => screen.queryByRole('navigation', { name: en.publications.covers })

async function open(path: string) {
  const { client } = renderApp(path)
  await settled(client)
  await screen.findByRole('navigation', { name: en.card.tabs })
  await settled(client)
}

describe("a song's publications beside its tabs", () => {
  it('shows each with its cover, leading to it, on any tab of the song', async () => {
    await open(`/works/${IDS.song}/score`)

    const links = within(strip()!).getAllByRole('link')
    expect(links.map((link) => link.getAttribute('href'))).toEqual([
      `/works/${IDS.video}`,
      `/works/${IDS.audio}`,
    ])
    // Named by its title and its kind: the picture alone says nothing to a reader.
    expect(links[0]).toHaveAccessibleName(/^Paper Lanterns \(clip\) · /)
    expect(links[0]!.querySelector('img')).not.toBeNull()
  })

  it('leaves out a publication with no picture yet', async () => {
    covers = covers.slice(0, 1)
    await open(`/works/${IDS.song}/score`)
    expect(within(strip()!).getAllByRole('link')).toHaveLength(1)
  })

  it('is not drawn while nothing has a picture', async () => {
    covers = []
    await open(`/works/${IDS.song}/score`)
    expect(strip()).toBeNull()
  })

  it('is not drawn for a song with one publication', async () => {
    workspace.links = workspace.links.filter((link) => link.work_id !== IDS.audio)
    const left = workspace.links.filter((link) => link.source_id === IDS.song)
    workspace.links = workspace.links.filter((link) => !left.slice(1).includes(link))
    await open(`/works/${IDS.song}/score`)
    expect(strip()).toBeNull()
  })

  it('draws none on a work that goes out itself', async () => {
    await open(`/works/${IDS.video}/overview`)
    expect(strip()).toBeNull()
  })
})
