import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import type { ListedPack, OpenedPack, PackCatalogue, PackEntry, StyleBrick } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { PacksDialog } from '@/features/styles/PacksDialog'
import { createQueryClient } from '@/lib/query/client'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend } from '@/test/backend'
import { studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import ru from '@/i18n/locales/ru.json'

/*
 * The catalogue of style packs (v0.131, FR-06): narrowed by half, a pack
 * opened into its bricks, installed whole or one style at a time. Since
 * v0.175 a site that cannot be reached is read from its kept copy and says
 * so, a pack whose sets are switched off says that too, and a style its
 * owner changed is read beside the pack's words.
 */

function entry(id: string, half: string, title: string, category?: string): PackEntry {
  return {
    id,
    version: '1.0.0',
    digest: 'x',
    title: { en: title, ru: title },
    description: { en: `${title}, described`, ru: title },
    half,
    category: category ?? (half === 'sound' ? 'genres' : 'photo-trends'),
    brick_count: 2,
    updated_at: '2026-11-18',
    manifest_url: `packs/${id}.json`,
  }
}

const film = entry('film-photo', 'picture', 'Film photography')
const lofi = entry('lofi-textures', 'sound', 'Lo-fi textures')

const mine = {
  id: 'b-grain',
  name: 'Hard grain',
  label: { en: 'Hard grain', ru: 'Зерно' },
  type_key: 'image-style',
  family: 'film-photo',
  description: 'hard grain, my own way',
  when_to_use: null,
  explanation: null,
  colours: [],
  origin: 'changed',
  source: 'pack:film-photo',
} as unknown as StyleBrick

function opened(off = false): OpenedPack {
  return {
    source: { kind: 'builtin' },
    entry: film,
    off,
    bricks: [
      {
        brick: {
          key: 'warm',
          type: 'image-style',
          label: { en: 'Warm stock', ru: 'Тёплая' },
          family: 'film-photo',
          description: 'warm film',
        },
        standing: 'absent',
        mine: null,
        scheme: null,
      },
      {
        brick: {
          key: 'grain',
          type: 'image-style',
          label: { en: 'Hard grain', ru: 'Зерно' },
          family: 'film-photo',
          description: 'hard grain',
        },
        standing: 'changed',
        mine,
        scheme: null,
      },
      {
        brick: {
          key: 'dead-centre',
          type: 'composition',
          label: { en: 'Dead centre', ru: 'Точно в центре' },
          family: 'film-photo',
          description: 'The hero large and dead centre.',
          framing: {
            layout: 'centre',
            column: 'centre',
            row: 'middle',
            size: 'large',
            crop: 'bust',
            place: 'bottom',
            depth: 'middle',
          },
        },
        standing: 'absent',
        mine: null,
        scheme: {
          width: 100,
          height: 100,
          colours: { background: '#EFEBE3', figure: '#57525F', ink: '#121114', accent: '#9D9A94' },
          shapes: [{ shape: 'rect', rect: { x: 0, y: 0, w: 100, h: 100 }, paint: 'background' }],
          hero: { x: 30, y: 20, w: 40, h: 60 },
          beside: [],
          cut: [],
          zones: [],
          mark: null,
        },
      },
    ],
  }
}

function catalogue(change: Partial<PackCatalogue> = {}): PackCatalogue {
  const listed: ListedPack[] = [
    { source: { kind: 'builtin' }, entry: film, standing: 'absent', off: false },
    { source: { kind: 'builtin' }, entry: lofi, standing: 'installed', off: false },
  ]
  return {
    packs: listed,
    failed: [],
    sources: [{ kind: 'builtin' }],
    reads: [{ source: { kind: 'builtin' }, state: { state: 'fresh' } }],
    offline: false,
    ...change,
  }
}

function mounted({ shown = catalogue(), off = false } = {}) {
  const workspace = studio()
  const backend = mockBackend({
    style_packs: () => shown,
    style_pack: () => opened(off),
    install_style_pack: () => ({ added: 1, renewed: 0, kept: 1, unfit: 0, previews: 0 }),
    restore_style_brick: () => ({ ...mine, origin: 'set', description: 'hard grain' }),
    update_profile_config: ({ config }) => ({ ...workspace.profile, config }),
  })
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <PacksDialog open onOpenChange={() => {}} />
      </ProfileContext.Provider>
    </Providers>,
  )
  return backend
}

async function openFilm() {
  const filmRow = (await screen.findByRole('heading', { name: /Film photography/ })).closest('li')!
  fireEvent.click(within(filmRow).getByRole('button', { name: en.packs.open }))
}

describe('the catalogue of style packs', () => {
  it('lists the packs with where each stands, narrowed by half', async () => {
    mounted()
    const filmRow = (await screen.findByRole('heading', { name: /Film photography/ })).closest(
      'li',
    )!
    expect(within(filmRow).getByText(en.packs.standing.absent)).toBeVisible()
    fireEvent.click(screen.getByRole('radio', { name: en.packs.halves.sound }))
    expect(screen.queryByRole('heading', { name: /Film photography/ })).toBeNull()
    expect(screen.getByRole('heading', { name: /Lo-fi textures/ })).toBeVisible()
  })

  // v0.266: the categories were one select of every half's, so one chosen
  // under Picture stayed chosen under Sound and the list came out empty.
  it('offers the subcategories of the chosen half, and lets go of one with its half', async () => {
    const light = entry('light-and-angle', 'picture', 'Light and angle', 'angles-light')
    mounted({
      shown: catalogue({
        packs: [film, light, lofi].map((one) => ({
          source: { kind: 'builtin' },
          entry: one,
          standing: 'absent',
          off: false,
        })),
      }),
    })
    await screen.findByRole('heading', { name: /Film photography/ })
    // Every half shown: no branch of any of them.
    expect(screen.queryByRole('group', { name: /Subcategories/ })).toBeNull()

    fireEvent.click(screen.getByRole('radio', { name: en.packs.halves.picture }))
    const branch = screen.getByRole('group', { name: 'Subcategories of Picture' })
    const offered = within(branch).getAllByRole('button')
    expect(offered.map((one) => one.textContent)).toEqual([
      `${en.packs.categories['photo-trends']} 1`,
      `${en.packs.categories['angles-light']} 1`,
    ])
    expect(within(branch).queryByText(en.packs.categories.genres)).toBeNull()
    expect(within(branch).getByText(en.packs.subcategoryHint)).toBeVisible()

    fireEvent.click(within(branch).getByRole('button', { name: /Angles and light/ }))
    expect(within(branch).getByRole('button', { name: /Angles and light/ })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    expect(within(branch).getByText(en.packs.categoryNotes['angles-light'])).toBeVisible()
    expect(screen.queryByRole('heading', { name: /Film photography/ })).toBeNull()
    expect(screen.getByRole('heading', { name: /Light and angle/ })).toBeVisible()

    // Another half: its own subcategories, none of them chosen.
    fireEvent.click(screen.getByRole('radio', { name: en.packs.halves.sound }))
    const sound = screen.getByRole('group', { name: 'Subcategories of Sound' })
    expect(within(sound).getByRole('button', { name: /Genres/ })).toHaveAttribute(
      'aria-pressed',
      'false',
    )
    expect(screen.getByRole('heading', { name: /Lo-fi textures/ })).toBeVisible()

    // And back: what was chosen under Picture is not remembered against it.
    fireEvent.click(screen.getByRole('radio', { name: en.packs.halves.picture }))
    expect(screen.getByRole('heading', { name: /Film photography/ })).toBeVisible()
    expect(screen.getByRole('heading', { name: /Light and angle/ })).toBeVisible()
  })

  // v0.266: the filters went up with the first pack scrolled past, and an
  // opened pack's Back and Install with its first style.
  it('holds the filters and the row of an opened pack out of what scrolls', async () => {
    mounted()
    await screen.findByRole('heading', { name: /Film photography/ })
    const held = () => document.querySelector('[data-dialog-panel]')!
    const scrolled = () => document.querySelector('[data-dialog-body]')!
    expect(held()).toContainElement(screen.getByRole('radiogroup', { name: en.packs.half }))
    expect(held()).toContainElement(screen.getByRole('searchbox', { name: en.packs.search }))
    expect(scrolled()).toContainElement(screen.getByRole('heading', { name: /Film photography/ }))
    expect(scrolled()).not.toContainElement(screen.getByRole('radiogroup', { name: en.packs.half }))

    await openFilm()
    await screen.findByText('Warm stock')
    expect(held()).toContainElement(screen.getByRole('button', { name: en.packs.back }))
    expect(held()).toContainElement(screen.getByRole('button', { name: en.packs.installPack }))
    expect(scrolled()).toContainElement(screen.getByText('Warm stock'))
    expect(scrolled()).not.toContainElement(screen.getByRole('button', { name: en.packs.back }))

    fireEvent.click(screen.getByRole('button', { name: en.packs.back }))
    expect(held()).toContainElement(screen.getByRole('radiogroup', { name: en.packs.half }))
  })

  // A subcategory the snapshot files a pack under is said in words, with a
  // line of what it holds, in both languages: one without them is drawn by
  // its key.
  it('has a name and a line for every subcategory of the shipped registry', () => {
    const index = JSON.parse(
      readFileSync('src-tauri/resources/style-registry/index.json', 'utf8'),
    ) as { packs: { category: string }[] }
    const filed = [...new Set(index.packs.map((one) => one.category))].sort()
    expect(filed.length).toBeGreaterThan(8)
    for (const words of [en.packs, ru.packs]) {
      expect(Object.keys(words.categories).sort()).toEqual(filed)
      expect(Object.keys(words.categoryNotes).sort()).toEqual(filed)
    }
  })

  it('opens a pack and installs it whole or one style at a time', async () => {
    const backend = mounted()
    await openFilm()

    const warm = (await screen.findByText('Warm stock')).closest('li')!
    fireEvent.click(within(warm).getByRole('button', { name: en.packs.installOne }))
    await waitFor(() =>
      expect(backend.argsOf('install_style_pack')[0]).toEqual({
        source: { kind: 'builtin' },
        pack: 'film-photo',
        only: ['warm'],
      }),
    )
    // The owner's own words are not installed over.
    const grain = screen.getByText('hard grain').closest('li')!
    expect(within(grain).getByRole('button', { name: en.packs.installOne })).toBeDisabled()

    fireEvent.click(screen.getByRole('button', { name: en.packs.installPack }))
    await waitFor(() => expect(backend.argsOf('install_style_pack')).toHaveLength(2))
    expect(backend.argsOf('install_style_pack')[1]).toMatchObject({ only: null })
  })

  it('draws a frame a pack ships as the constructor draws a layout', async () => {
    mounted()
    await openFilm()
    const frame = (await screen.findByText('The hero large and dead centre.')).closest('li')!
    expect(within(frame).getByRole('img', { name: 'Dead centre' })).toBeVisible()
    const warm = screen.getByText('Warm stock').closest('li')!
    expect(within(warm).queryByRole('img')).toBeNull()
  })

  it('says a site was read from its kept copy, found offline rather than switched', async () => {
    const site = { kind: 'url', location: 'https://packs.example.org/' } as const
    mounted({
      shown: catalogue({
        sources: [{ kind: 'builtin' }, site],
        reads: [
          { source: { kind: 'builtin' }, state: { state: 'fresh' } },
          { source: site, state: { state: 'cached', at: '2026-12-01T10:00:00Z' } },
        ],
        offline: true,
      }),
    })
    expect(await screen.findByText(en.packs.offlineNote)).toBeVisible()
    expect(screen.getByText(/packs\.example\.org/)).toBeVisible()
    expect(screen.queryByRole('switch')).toBeNull()
  })

  it('reads a changed style beside the pack and gives it the pack words back', async () => {
    const backend = mounted()
    await openFilm()
    const grain = (await screen.findByText('hard grain')).closest('li')!
    fireEvent.click(within(grain).getByRole('button', { name: en.packs.compare }))
    expect(within(grain).getByLabelText(en.styles.diff.title)).toHaveTextContent(
      en.styles.diff.field.description,
    )
    fireEvent.click(within(grain).getByRole('button', { name: en.packs.takeTheirs }))
    await waitFor(() => expect(backend.argsOf('restore_style_brick')).toEqual([{ id: 'b-grain' }]))
  })

  it('says a pack is switched off and switches its sets on again', async () => {
    const backend = mounted({ off: true })
    await openFilm()
    expect(await screen.findByText(en.packs.offNote)).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: en.packs.switchOn }))
    await waitFor(() => expect(backend.argsOf('update_profile_config')).toHaveLength(1))
  })
})
