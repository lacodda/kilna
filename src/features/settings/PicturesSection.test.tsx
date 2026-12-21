import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { PictureEstimate, PicturesState } from '@/lib/api/types'
import { keepProfileDraft } from '@/lib/profileDraft'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Settings -> Files -> Pictures (v0.260): the switch that keeps the
 * space's pictures as WebP is asked once, with what it would write and
 * free in front of the person, and kept the moment they say yes - not
 * left in the profile's draft for a save they may never press.
 */

let backend: Backend
let state: PicturesState

const ESTIMATE: PictureEstimate = {
  ready: { pictures: 412, bytes: 1_400_000_000 },
  waiting: { pictures: 30, bytes: 90_000_000 },
  freed: 1_100_000_000,
  sampled: 9,
}

beforeEach(() => {
  const workspace = studio()
  keepProfileDraft(workspace.profile.id, null)
  state = {
    on: false,
    sweep: { running: false, done: 0, total: 0, freed: 0, kept: 0, failed: 0 },
    held: { pictures: 0, bytes: 0 },
  }
  backend = mockBackend({
    ...answersFor(workspace),
    pictures_state: () => state,
    pictures_estimate: () => ESTIMATE,
    pictures_set_webp: ({ on }) => {
      state = { ...state, on: on as boolean }
      return workspace.profile
    },
  })
})

const open = async () => {
  const app = renderApp('/settings/files')
  const region = await screen.findByRole('region', { name: en.picturesSettings.title })
  await settled(app.client)
  return { ...app, region }
}

describe('pictures kept as WebP', () => {
  it('says what it would write and free before it is turned on', async () => {
    const { region, client } = await open()

    fireEvent.click(within(region).getByRole('switch', { name: en.picturesSettings.webp }))
    const dialog = await screen.findByRole('dialog', { name: en.picturesSettings.askTitle })
    await waitFor(() => expect(within(dialog).getByText(/412 pictures/)).toBeInTheDocument())
    expect(within(dialog).getByText(/30 more pictures/)).toBeInTheDocument()
    expect(within(dialog).getByText(en.picturesSettings.trash)).toBeInTheDocument()
    expect(backend.argsOf('pictures_set_webp'), 'nothing written before yes').toEqual([])

    fireEvent.click(within(dialog).getByRole('button', { name: en.picturesSettings.confirm }))
    await settled(client)

    expect(backend.argsOf('pictures_set_webp')).toEqual([{ on: true }])
    expect(backend.argsOf('update_profile_config'), 'not through the draft').toEqual([])
  })

  it('turns off at once, and says what the trash holds', async () => {
    state = { ...state, on: true, held: { pictures: 12, bytes: 40_000_000 } }
    const { region, client } = await open()

    expect(within(region).getByText(/12 originals in the trash/)).toBeInTheDocument()
    fireEvent.click(within(region).getByRole('switch', { name: en.picturesSettings.webp }))
    await settled(client)

    expect(screen.queryByRole('dialog')).toBeNull()
    expect(backend.argsOf('pictures_set_webp')).toEqual([{ on: false }])
  })
})
