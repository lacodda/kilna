import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import type { ProfileConfig, StyleBrick, StyleType } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { BrickPick } from '@/features/cover/BrickPick'
import { fillsPlace, isLayer, LAYERS } from '@/lib/layers'
import { createQueryClient } from '@/lib/query/client'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend } from '@/test/backend'
import { studio } from '@/test/workspace'
import music from '@/test/fixtures/profiles/music.json'

/*
 * A place of the cover asks for a form, and a layer's type is drawn as
 * pictures too (v0.266): the picture's style offered every light, look,
 * place, angle, pose, lens and grade beside the image styles. A layer's
 * brick is offered in the layer of its own name and nowhere else.
 */

const types = (music as unknown as { config: ProfileConfig }).config.style_types as StyleType[]

function brick(id: string, type_key: string, name: string): StyleBrick {
  return {
    id,
    name,
    label: null,
    type_key,
    family: null,
    description: `${name}, described`,
    when_to_use: null,
    explanation: null,
    colours: [],
    status: 'ready',
    origin: 'own',
  } as unknown as StyleBrick
}

const BRICKS = [
  brick('b-style', 'image-style', 'Linocut'),
  brick('b-light', 'lighting', 'Hard noon sun'),
  brick('b-look', 'look', 'Raincoat'),
  brick('b-lens', 'optics', 'Fisheye'),
  brick('b-letters', 'typography', 'Grotesque'),
]

function mounted(place: { form: 'picture' | 'lettering'; typeKey?: string }) {
  const workspace = studio()
  const profile = {
    ...workspace.profile,
    config: { ...workspace.profile.config, style_types: types },
  }
  mockBackend({ list_style_bricks: () => BRICKS })
  render(
    <MemoryRouter>
      <Providers client={createQueryClient()}>
        <ProfileContext.Provider value={profile}>
          <BrickPick
            label="Image style"
            form={place.form}
            typeKey={place.typeKey}
            brickId={null}
            houseStyles={[]}
            onChange={() => {}}
          />
        </ProfileContext.Provider>
      </Providers>
    </MemoryRouter>,
  )
}

async function offered(): Promise<string[]> {
  const button = screen.getByRole('button', { name: /Image style/ })
  await waitFor(() => expect(button).toBeEnabled())
  fireEvent.click(button)
  const list = await screen.findByRole('list', { name: 'Image style' })
  return [...list.querySelectorAll('[data-style-card] b')].map((one) => one.textContent ?? '')
}

describe('a place of the cover that the style dictionary fills', () => {
  it("offers the picture's style image styles only", async () => {
    mounted({ form: 'picture' })
    expect(await offered()).toEqual(['Linocut'])
  })

  it('offers a layer the bricks of the type of its own name', async () => {
    mounted({ form: 'picture', typeKey: 'lighting' })
    expect(await offered()).toEqual(['Hard noon sun'])
  })

  it('holds the shipped profile to it: no layer fills a place by its form', () => {
    const drawnAsPictures = types.filter((type) => (type.form ?? 'picture') === 'picture')
    const layers = drawnAsPictures.filter((type) => isLayer(type.key)).map((type) => type.key)
    // The seven the picker used to offer as styles; `layering` is retired
    // and still a layer's type.
    expect(layers).toEqual(
      expect.arrayContaining([
        'look',
        'environment',
        'angle',
        'pose',
        'lighting',
        'optics',
        'grading',
      ]),
    )
    for (const type of types) {
      if (isLayer(type.key)) expect(fillsPlace(type, type.form ?? 'picture')).toBe(false)
    }
    expect(
      drawnAsPictures.filter((type) => fillsPlace(type, 'picture')).map((type) => type.key),
    ).toEqual(['image-style', 'character'])
    expect(LAYERS.every(isLayer)).toBe(true)
  })
})
