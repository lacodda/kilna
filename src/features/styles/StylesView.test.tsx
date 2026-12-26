import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import type { Asset, NewAsset, NewStyleBrick, StyleBrick } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { typeInto } from '@/test/typing'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { keepRecent } from '@/lib/styleChoice'

/*
 * The style dictionary: a grid of cards, the open style as a panel beside
 * it, and a style made in one gesture from the pictures that bring it.
 *
 * Until v0.79 a style was edited in a dialog with a Save button, and made in
 * three steps - a dialog for its name, a save, a second opening to hang a
 * picture on it - while the hint promised a drop that did not exist.
 */

const MADE = 'b-made'

let backend: Backend
let workspace: Studio

function asset(id: string, brick: string, name: string): Asset {
  return {
    trial_id: null,
    id,
    profile_id: IDS.profile,
    work_id: null,
    release_id: null,
    kind: 'attachment',
    path: `C:/ws/media/${id}.png`,
    label: null,
    original_name: name,
    style_brick_id: brick,
    note_id: null,
    canon_fact_id: null,
    size_bytes: 0,
    created_at: NOW,
  }
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    create_style_brick: ({ brick }) => {
      const made: StyleBrick = {
        trial_id: null,
        ...(brick as NewStyleBrick),
        id: MADE,
        profile_id: IDS.profile,
        description: null,
        hint: null,
        status: 'draft',
        created_at: NOW,
        updated_at: NOW,
        reference_count: 0,
        label: null,
        family: null,
        when_to_use: null,
        explanation: (brick as NewStyleBrick).explanation ?? null,
        colours: [],
        sample: null,
        set_key: null,
        origin: 'own',
      }
      workspace.bricks.push(made)
      return made
    },
    attach_asset: ({ source, asset: to }) =>
      asset('a-dropped', (to as NewAsset).style_brick_id ?? '', String(source)),
    paste_style_reference: ({ id, name }) => asset('a-pasted', String(id), String(name)),
    update_style_brick: ({ id, patch }) => {
      const brick = workspace.bricks.find((one) => one.id === id)!
      Object.assign(brick, patch, { updated_at: '2026-09-15T10:05:00Z' })
      return brick
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** A picture on the clipboard, pasted with Ctrl+V anywhere in the window. */
function paste(file: File) {
  const event = new Event('paste', { bubbles: true, cancelable: true })
  Object.defineProperty(event, 'clipboardData', { value: { files: [file] } })
  window.dispatchEvent(event)
}

describe('the sets, the star and the switch (v0.132)', () => {
  function filed() {
    workspace.bricks.push({
      ...workspace.bricks[0]!,
      id: 'b-filed',
      type_key: 'image-style',
      name: 'Gouache cover',
      family: 'classic',
    })
  }

  it('stars a style and switches it off from its card', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    const card = (await screen.findByRole('button', { name: /Dusk over water/ })).closest('li')!
    fireEvent.click(within(card).getByRole('button', { name: en.styles.favorite }))
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toContainEqual({
        id: IDS.brick,
        patch: { favorite: true },
      }),
    )
    fireEvent.click(within(card).getByRole('switch', { name: en.styles.enabled }))
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toContainEqual({
        id: IDS.brick,
        patch: { status: 'dropped' },
      }),
    )
  })

  it('narrows to a set and switches the whole set off in the profile', async () => {
    filed()
    const saved = vi.fn((args: Record<string, unknown>) => ({
      ...workspace.profile,
      config: args.config,
    }))
    backend.answer('update_profile_config', saved)
    const { client } = renderApp('/styles')
    await settled(client)
    const sets = await screen.findByRole('navigation', { name: en.styles.sets })
    fireEvent.click(within(sets).getByRole('button', { name: /Classic/ }))
    await settled(client)
    expect(screen.getByRole('button', { name: /Gouache cover/ })).toBeVisible()
    expect(screen.queryByRole('button', { name: /Dusk over water/ })).toBeNull()

    fireEvent.click(within(sets).getByRole('switch', { name: /Classic/ }))
    await waitFor(() => expect(saved).toHaveBeenCalled())
    const config = saved.mock.calls[0]![0].config as {
      style_types: { key: string; families?: { key: string; off?: boolean }[] }[]
    }
    const image = config.style_types.find((one) => one.key === 'image-style')!
    expect(image.families!.find((one) => one.key === 'classic')!.off).toBe(true)
  })

  it('narrows to the starred', async () => {
    filed()
    workspace.bricks[1]!.favorite = true
    const { client } = renderApp('/styles')
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: new RegExp(en.styles.favorites) }))
    await settled(client)
    expect(screen.getByRole('button', { name: /Gouache cover/ })).toBeVisible()
    expect(screen.queryByRole('button', { name: /Dusk over water/ })).toBeNull()
  })

  it('narrows to the ones taken last, and stars one by its key', async () => {
    filed()
    keepRecent(workspace.bricks[1]!.id)
    const { client } = renderApp('/styles')
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: new RegExp(en.styles.recent) }))
    await settled(client)
    const card = screen.getByRole('button', { name: /Gouache cover/ })
    expect(screen.queryByRole('button', { name: /Dusk over water/ })).toBeNull()
    fireEvent.keyDown(card, { key: 'а', code: 'KeyF' })
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toContainEqual({
        id: workspace.bricks[1]!.id,
        patch: { favorite: true },
      }),
    )
    localStorage.clear()
  })
})

describe('movements and heroes (v0.133)', () => {
  it('keeps the movements in a branch of their own', async () => {
    workspace.bricks.push({
      ...workspace.bricks[0]!,
      id: 'b-blink',
      type_key: 'motion-subject',
      name: 'Blink',
      description: 'MOTION: the subject blinks; nothing else moves.',
      family: 'face',
    })
    const { client } = renderApp('/styles')
    await settled(client)
    expect(screen.queryByRole('button', { name: /Blink/ })).toBeNull()
    fireEvent.click(screen.getByRole('radio', { name: en.styles.motion }))
    await settled(client)
    expect(await screen.findByRole('button', { name: /Blink/ })).toBeVisible()
    expect(screen.queryByRole('button', { name: /Dusk over water/ })).toBeNull()
  })

  it('mirrors the heroes of the canon where the character type is', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    const types = screen.getByRole('group', { name: en.styles.type })
    fireEvent.click(within(types).getByRole('button', { name: /Character/ }))
    await settled(client)
    const mirror = await screen.findByRole('region', { name: en.styles.heroesOfCanon })
    expect(within(mirror).getByText('The lantern keeper')).toBeVisible()
  })
})

describe('the style dictionary', () => {
  it('opens a style beside the cards, and writes it as it is typed into', async () => {
    const { client } = renderApp('/styles')
    await settled(client)

    const card = await screen.findByRole('button', { name: /Dusk over water/ })
    await act(async () => fireEvent.click(card))
    await settled(client)

    // A panel of the screen, not a dialog over it: the cards stay in reach,
    // narrowed to a column beside it, and the open one says so.
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('button', { name: /Dusk over water/ })).toHaveAttribute(
      'aria-current',
      'true',
    )

    const description = await screen.findByRole('textbox', { name: en.styles.description })
    fireEvent.change(description, { target: { value: 'Low sun, teal against amber.' } })
    // No Save button: the pause after the typing writes it.
    expect(screen.queryByRole('button', { name: en.dialog.save })).toBeNull()
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toEqual([
        { id: IDS.brick, patch: { description: 'Low sun, teal against amber.' } },
      ]),
    )
    expect(backend.unanswered).toEqual([])
  })

  it('leaves nothing behind when a new style is closed unwritten', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    await act(async () =>
      fireEvent.click(await screen.findByRole('button', { name: en.styles.new })),
    )
    const name = await screen.findByRole('textbox', { name: en.styles.name })
    expect(name).toHaveValue(en.styles.untitled)
    expect(name).toHaveFocus()
    // A status picked on an empty page is no style yet.
    fireEvent.click(screen.getByRole('radio', { name: en.styles.status.ready }))

    fireEvent.click(screen.getByRole('button', { name: en.styles.close }))
    await act(() => new Promise((resolve) => setTimeout(resolve, 700)))
    await settled(client)
    expect(screen.queryByRole('textbox', { name: en.styles.name })).toBeNull()
    expect(backend.argsOf('create_style_brick')).toEqual([])
    expect(backend.unanswered).toEqual([])
  })

  it('makes a new style with its first words, once, and goes on in the same editor', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    await act(async () =>
      fireEvent.click(await screen.findByRole('button', { name: en.styles.new })),
    )
    const words = await screen.findByRole('textbox', { name: en.styles.description })
    fireEvent.change(words, { target: { value: 'Charcoal on raw paper.' } })
    await waitFor(() => expect(backend.argsOf('create_style_brick')).toHaveLength(1))
    await settled(client)
    expect(backend.argsOf('create_style_brick')[0]).toEqual({
      brick: {
        type_key: 'image-style',
        name: en.styles.untitled,
        description: 'Charcoal on raw paper.',
      },
    })

    // The box being typed into is the one that was there before the style was.
    expect(screen.getByRole('textbox', { name: en.styles.description })).toBe(words)
    fireEvent.change(words, { target: { value: 'Charcoal on raw paper, smudged.' } })
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toEqual([
        { id: MADE, patch: { description: 'Charcoal on raw paper, smudged.' } },
      ]),
    )
    expect(backend.argsOf('create_style_brick')).toHaveLength(1)
    expect(backend.unanswered).toEqual([])
  })

  it('makes a style of a pasted picture and opens it, named to be typed over', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    await screen.findByText('Dusk over water')

    await act(async () => {
      paste(new File([new Uint8Array([137, 80, 78, 71])], 'dusk.png', { type: 'image/png' }))
      await new Promise((resolve) => setTimeout(resolve, 20))
    })
    await settled(client)

    // Made in the profile's first type, since no type is picked.
    expect(backend.argsOf('create_style_brick')).toEqual([
      { brick: { type_key: 'image-style', name: en.styles.untitled } },
    ])
    expect(backend.argsOf('paste_style_reference')).toEqual([
      { id: MADE, bytes: [137, 80, 78, 71], name: 'dusk.png' },
    ])
    const name = await screen.findByRole('textbox', { name: en.styles.name })
    expect(name).toHaveValue(en.styles.untitled)
    expect(name).toHaveFocus()
    expect(backend.unanswered).toEqual([])
  })

  it('makes a style of the pictures dropped on the dashed card, and leaves the rest', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    const main = await screen.findByRole('main')
    await within(main).findByText(en.styles.dropHint)
    // The drop listener is subscribed a turn after the card mounts.
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)))

    await act(async () => {
      await emit('tauri://drag-drop', {
        paths: ['C:\\refs\\dusk.png', 'C:\\refs\\notes.txt'],
        position: { x: 0, y: 0 },
      })
      await new Promise((resolve) => setTimeout(resolve, 20))
    })
    await settled(client)

    expect(backend.argsOf('create_style_brick')).toHaveLength(1)
    // Asked of nothing: a style's picture is no work's file (v0.191).
    expect(backend.argsOf('attach_asset')).toEqual([
      { source: 'C:\\refs\\dusk.png', asset: { style_brick_id: MADE }, twin: null },
    ])
    expect(await screen.findByText(en.styles.notPictures.replace('{{count}}', '1'))).toBeVisible()
    expect(await screen.findByRole('textbox', { name: en.styles.name })).toHaveValue(
      en.styles.untitled,
    )
    expect(backend.unanswered).toEqual([])
  })
})

/** A brick of the starter set, as the seeding leaves it. */
function fromTheSet(change: Partial<StyleBrick> = {}): StyleBrick {
  return {
    trial_id: null,
    id: 'b-set',
    profile_id: IDS.profile,
    type_key: 'image-style',
    name: 'Woodcut',
    description: 'STYLE: woodcut relief print.',
    hint: null,
    status: 'ready',
    created_at: NOW,
    updated_at: NOW,
    reference_count: 0,
    label: { en: 'Woodcut', ru: 'Ксилография' },
    family: 'classic',
    when_to_use: 'Raw, earthy songs.',
    explanation: null,
    colours: ['#121114', '#E8DCC4'],
    sample: null,
    set_key: 'woodcut',
    origin: 'set',
    ...change,
  }
}

describe('the starter set in the dictionary (v0.87)', () => {
  it('names the type of space a style was given by', async () => {
    workspace.bricks.push(
      fromTheSet({ origin: 'changed', set_key: null, source: 'type:type-1', family: '' }),
    )
    backend.answer('list_space_types', () => [
      {
        id: 'type-1',
        name: 'Night Shift',
        description: null,
        kind: 'music',
        work_kinds: 1,
        styles: 1,
        created_at: NOW,
        updated_at: NOW,
      },
    ])
    const { client } = renderApp('/styles/b-set')
    await settled(client)
    expect(
      await screen.findByText(en.styles.originType.changed.replace('{{type}}', 'Night Shift')),
    ).toBeVisible()
    expect(screen.getByRole('button', { name: en.styles.restoreType })).toBeVisible()
  })

  it('says where a style came from, and puts a changed one back as the set has it', async () => {
    workspace.bricks.push(fromTheSet({ origin: 'changed', description: 'My own words.' }))
    backend.answer('style_brick_shipped', () => ({
      from: { kind: 'set' },
      type_key: 'image-style',
      name: 'Woodcut',
      label: { en: 'Woodcut', ru: 'Ксилография' },
      family: 'classic',
      description: 'STYLE: woodcut relief print.',
      when_to_use: 'Raw, earthy songs.',
      explanation: null,
      colours: ['#121114', '#E8DCC4'],
      sample: null,
      contract: {},
      facets: [],
      newer: false,
    }))
    backend.answer('restore_style_brick', ({ id }) => {
      const brick = workspace.bricks.find((one) => one.id === id)!
      Object.assign(brick, { origin: 'set', description: 'STYLE: woodcut relief print.' })
      return brick
    })
    const { client } = renderApp('/styles/b-set')
    await settled(client)

    expect(await screen.findAllByText(en.styles.origin.changed)).not.toHaveLength(0)
    // Its own words read beside the set's, field by field (v0.175).
    await act(async () =>
      fireEvent.click(await screen.findByRole('button', { name: en.styles.compare })),
    )
    expect(
      within(screen.getByLabelText(en.styles.diff.title)).getByText(
        en.styles.diff.field.description,
      ),
    ).toBeVisible()
    await act(async () => fireEvent.click(screen.getByRole('button', { name: en.styles.restore })))
    await settled(client)
    expect(backend.argsOf('restore_style_brick')).toEqual([{ id: 'b-set' }])
    expect(await screen.findByRole('textbox', { name: en.styles.description })).toHaveValue(
      'STYLE: woodcut relief print.',
    )
    expect(screen.queryByRole('button', { name: en.styles.restore })).toBeNull()
    expect(backend.unanswered).toEqual([])
  })

  it('narrows to the styles of one origin', async () => {
    workspace.bricks.push(fromTheSet())
    const { client } = renderApp('/styles')
    await settled(client)
    await screen.findByText('Woodcut')

    await act(async () =>
      fireEvent.click(screen.getByRole('button', { name: en.styles.originFilter.own })),
    )
    expect(screen.queryByText('Woodcut')).toBeNull()
    expect(screen.getByText('Dusk over water')).toBeVisible()

    await act(async () =>
      fireEvent.click(screen.getByRole('button', { name: en.styles.originFilter.set })),
    )
    expect(screen.getByText('Woodcut')).toBeVisible()
    expect(screen.queryByText('Dusk over water')).toBeNull()
  })

  it('reads a retired type and makes nothing new of it', async () => {
    const { client } = renderApp('/styles')
    await settled(client)
    await screen.findByText('Dusk over water')

    await act(async () => fireEvent.click(screen.getByRole('button', { name: /^Layers/ })))
    await settled(client)
    expect(
      await screen.findByText(en.styles.retiredTitle.replace('{{type}}', 'Layers')),
    ).toBeVisible()
    // No dashed card under it, and "New style" writes one in a living type.
    expect(screen.queryByText(en.styles.dropHint)).toBeNull()
    await act(async () => fireEvent.click(screen.getByRole('button', { name: en.styles.new })))
    await settled(client)
    fireEvent.change(await screen.findByRole('textbox', { name: en.styles.name }), {
      target: { value: 'Charcoal' },
    })
    await waitFor(() =>
      expect(backend.argsOf('create_style_brick')).toEqual([
        { brick: { type_key: 'image-style', name: 'Charcoal' } },
      ]),
    )
  })

  it('draws a background by its colour and keeps the colour typed until it is one', async () => {
    workspace.bricks.push(
      fromTheSet({
        id: 'b-bg',
        type_key: 'background',
        name: 'Paper',
        label: { en: 'Paper', ru: 'Бумага' },
        family: null,
        colours: ['#EFEBE3'],
        set_key: 'background-paper',
      }),
    )
    const { client } = renderApp('/styles/b-bg')
    await settled(client)

    const hex = await screen.findByPlaceholderText('#RRGGBB')
    expect(hex).toHaveValue('#EFEBE3')
    fireEvent.change(hex, { target: { value: '#1e9' } })
    await act(() => new Promise((resolve) => setTimeout(resolve, 700)))
    expect(backend.argsOf('update_style_brick')).toEqual([])
    fireEvent.change(hex, { target: { value: '#1e9e95' } })
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toEqual([
        { id: 'b-bg', patch: { colours: ['#1E9E95'] } },
      ]),
    )
  })

  // v0.90.3: a ground may be a gradient, drawn as one and grown a stop at a time.
  it('draws a gradient ground as its gradient and writes a new stop in order', async () => {
    workspace.bricks.push(
      fromTheSet({
        id: 'b-sunset',
        type_key: 'background',
        name: 'Sunset',
        label: { en: 'Sunset', ru: 'Закат' },
        family: null,
        colours: ['#FA8072', '#F4A261'],
        set_key: 'background-sunset',
      }),
    )
    const { client } = renderApp('/styles/b-sunset')
    await settled(client)

    const card = (await screen.findAllByText('Sunset')).find((node) => node.closest('li') !== null)
    const swatch = card?.closest('li')?.querySelector<HTMLElement>('[style*="gradient"]')
    expect(swatch?.style.background).toContain('linear-gradient')

    expect(
      screen.getAllByPlaceholderText('#RRGGBB').map((box) => (box as HTMLInputElement).value),
    ).toEqual(['#FA8072', '#F4A261'])
    fireEvent.click(screen.getByRole('button', { name: en.styles.addStop }))
    const boxes = screen.getAllByPlaceholderText('#RRGGBB')
    expect(boxes).toHaveLength(3)
    fireEvent.change(boxes[2]!, { target: { value: '#f5e3a3' } })
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick').at(-1)).toEqual({
        id: 'b-sunset',
        patch: { colours: ['#FA8072', '#F4A261', '#F5E3A3'] },
      }),
    )
  })
})

describe('the contract offers its tags (v0.205)', () => {
  it('adds a tag of the picture and one another style gives in one press each', async () => {
    workspace.bricks.push(
      fromTheSet({
        id: 'b-noir',
        name: 'Noir',
        set_key: 'noir',
        contract: { provides: ['color:mono'] },
      }),
      fromTheSet({ id: 'b-mine', name: 'Mine', set_key: null, origin: 'own' }),
    )
    const { client } = renderApp('/styles/b-mine')
    await settled(client)

    const needs = await screen.findByRole('group', { name: en.styles.contract.needs })
    const picture = within(needs).getByRole('group', { name: en.styles.contract.fromPicture })
    await act(async () =>
      fireEvent.click(within(picture).getByRole('button', { name: 'crop:min:waist' })),
    )
    const others = within(needs).getByRole('group', { name: en.styles.contract.fromStyles })
    await act(async () =>
      fireEvent.click(within(others).getByRole('button', { name: 'color:mono' })),
    )
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toContainEqual({
        id: 'b-mine',
        patch: {
          contract: { needs: ['crop:min:waist', 'color:mono'], provides: [], conflicts: [] },
        },
      }),
    )
    // A tag held is offered no more, and what a style gives is never what
    // the picture already says.
    expect(within(needs).queryByRole('button', { name: 'color:mono' })).toBeNull()
    const gives = screen.getByRole('group', { name: en.styles.contract.provides })
    expect(within(gives).queryByRole('group', { name: en.styles.contract.fromPicture })).toBeNull()
    expect(within(gives).getByRole('button', { name: 'color:mono' })).toBeVisible()
  })
})

describe('what a style is found by (v1.0)', () => {
  const pick = async (box: HTMLElement, typed: string, option: string) => {
    fireEvent.click(box)
    typeInto(box, typed)
    fireEvent.click(await screen.findByRole('option', { name: option }))
    // Closed as a person leaves it: while it is open the rest of the screen
    // is out of the reading.
    fireEvent.keyDown(box, { key: 'Escape' })
  }

  it('narrows the dictionary by facets and by the pack a style came in', async () => {
    workspace.bricks.push(
      fromTheSet({
        id: 'b-neon',
        name: 'Neon tube',
        label: null,
        family: 'night-city',
        set_key: 'neon',
        facets: ['era:1980s', 'genre:club', 'technique:light'],
        source: 'pack:night-city',
      }),
      fromTheSet({
        id: 'b-poster',
        name: 'Club poster',
        label: null,
        set_key: 'poster',
        facets: ['era:1970s', 'genre:club', 'technique:print'],
      }),
    )
    const { client } = renderApp('/styles')
    await settled(client)
    const box = await screen.findByRole('combobox', { name: en.styles.facets.filter })
    await pick(box, 'club', en.styles.facets.values.genre_club)
    expect(screen.getByRole('button', { name: /Neon tube/ })).toBeVisible()
    expect(screen.getByRole('button', { name: /Club poster/ })).toBeVisible()
    expect(screen.queryByRole('button', { name: /Dusk over water/ })).toBeNull()

    await pick(box, 'night-city', 'night-city')
    expect(screen.getByRole('button', { name: /Neon tube/ })).toBeVisible()
    expect(screen.queryByRole('button', { name: /Club poster/ })).toBeNull()

    // Each is let go on its own.
    await act(async () =>
      fireEvent.click(screen.getByRole('button', { name: /^Remove night-city/ })),
    )
    expect(screen.getByRole('button', { name: /Club poster/ })).toBeVisible()
  })

  it('writes the facets of the open style in the order of the vocabulary', async () => {
    workspace.bricks.push(
      fromTheSet({
        id: 'b-mine',
        name: 'Mine',
        set_key: null,
        origin: 'own',
        facets: ['genre:club'],
      }),
    )
    const { client } = renderApp('/styles/b-mine')
    await settled(client)
    const box = await screen.findByRole('combobox', { name: en.styles.facets.add })
    await pick(box, '1980', en.styles.facets.values.era_1980s)
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toContainEqual({
        id: 'b-mine',
        patch: { facets: ['era:1980s', 'genre:club'] },
      }),
    )
  })
})
