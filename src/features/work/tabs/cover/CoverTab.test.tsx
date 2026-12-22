import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Asset, Cover, CoverView, IdeaCard, Scheme, WorkPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { openSection } from '@/test/sections'
import { answersFor, coverOf, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The cover constructor (v0.88): what a cover is built from on the left,
 * the prompt written from it on the right. The prompt itself is the
 * backend's (`cover_view`), so these hold the window to what it sends: the
 * whole cover with each choice, the shape it asks the prompt for, the copy
 * it records, the picture it makes the cover.
 */

let backend: Backend
let workspace: Studio

const SCHEME: Scheme = {
  width: 100,
  height: 100,
  colours: { background: '#EFEBE3', figure: '#57525F', ink: '#121114', accent: '#9D9A94' },
  shapes: [{ shape: 'rect', rect: { x: 0, y: 0, w: 100, h: 100 }, paint: 'background' }],
  hero: { x: 30, y: 20, w: 40, h: 60 },
  beside: [],
  cut: [],
  zones: [],
  mark: null,
}

/** The view of a built cover, with the layouts and a detail to switch. */
function builtView(over: Partial<CoverView> = {}): CoverView {
  return {
    built: true,
    prompts: { picture: 'FRAME: a wide 16:9 cover.', negative: 'No watermark.', typography: null },
    format: '16:9',
    title_rules: { band: 'frame' },
    formats: [
      { door: 'youtube', label: 'YouTube', format: '16:9', held: true },
      { door: 'streaming', label: 'Streaming', format: '1:1', held: false },
    ],
    scheme: SCHEME,
    layouts: [
      {
        framing: {
          layout: 'emblemRight',
          column: 'right',
          row: 'middle',
          size: 'emblem',
          crop: 'bust',
          place: 'left',
          depth: 'middle',
        },
        scheme: SCHEME,
        preset: null,
      },
    ],
    title: 'Paper Lanterns',
    source_title: 'Paper Lanterns',
    slots: [],
    details: [
      {
        id: 'detail-cat',
        name: 'A cat hides in the picture',
        template: 'a small black cat hides somewhere',
        places: ['cover', 'frame'],
        needs_translation: false,
        default_on: true,
        on: true,
      },
    ],
    marks: [],
    palette: [],
    house_styles: [],
    heroes: [],
    references: [],
    problems: [],
    sent_differs: false,
    mark_box: null,
    ...over,
  }
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    update_work: ({ id, patch }) => {
      const work = workspace.works.find((one) => one.id === id)!
      Object.assign(work, patch as WorkPatch)
      return work
    },
    choose_cover: ({ id }) => ({ id }),
  })
})

afterEach(() => {
  localStorage.removeItem('kilna.open')
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function openCover(workId: string, section?: string) {
  const { client } = renderApp(`/works/${workId}/cover`)
  await screen.findByRole('region', { name: en.cover.idea.title })
  await settled(client)
  if (section !== undefined) await openSection(section)
}

/** The covers the window sent, oldest first. */
const sent = () =>
  backend
    .argsOf('update_work')
    .map((args) => (args.patch as WorkPatch).cover)
    .filter((cover) => cover !== undefined)

describe('a cover written by hand', () => {
  it('is its own words, and an edit sends the whole cover with them', async () => {
    await openCover(IDS.audio)
    expect(screen.getByText(en.cover.prompt.byHand)).toBeInTheDocument()

    const box = screen.getByRole('textbox', { name: en.cover.prompt.part.picture })
    expect(box).toHaveValue('a paper lantern on dark water, seen from above')
    fireEvent.focus(box)
    fireEvent.change(box, { target: { value: 'a paper lantern at dawn' } })
    fireEvent.blur(box)

    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]).toEqual(coverOf({ picture: 'a paper lantern at dawn' }))
  })
})

describe('the constructor', () => {
  it('sets the frame a layout starts from when one is picked', async () => {
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio, en.cover.framing.title)

    fireEvent.click(screen.getByRole('button', { name: en.cover.layout.emblemRight }))

    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.framing).toEqual(builtView().layouts[0]!.framing)
    // The rest of the cover travels with it, as it was.
    expect(sent()[0]?.picture).toBe('a paper lantern on dark water, seen from above')
  })

  it('keeps what the scene keeps out on the cover, beside the scene', async () => {
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio)

    const box = screen.getByRole('textbox', { name: en.cover.avoid.title })
    fireEvent.focus(box)
    fireEvent.change(box, { target: { value: 'gallows, blood on the snow' } })
    fireEvent.blur(box)

    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.avoid).toBe('gallows, blood on the snow')
    // The person's own negative is a word of its own and stays as it was.
    expect(sent()[0]?.negative).toBe('')
  })

  it('asks for the prompt in the shape picked among the doors', async () => {
    backend.answer('cover_view', ({ format }) =>
      builtView({ format: (format as string | null) ?? '16:9' }),
    )
    await openCover(IDS.audio)

    fireEvent.click(screen.getByRole('radio', { name: /1:1/ }))

    await waitFor(() =>
      expect(backend.argsOf('cover_view').map((args) => args.format)).toContain('1:1'),
    )
    expect(await screen.findByText(en.cover.formatNotHeld)).toBeInTheDocument()
  })

  // v0.90.3: accents of the dictionary sit beside the channel's palette, and
  // a gradient one lands on the cover with every stop.
  it('offers the accents of the dictionary beside the palette, and keeps a gradient whole', async () => {
    workspace.bricks.push({
      trial_id: null,
      id: 'accent-sunset',
      profile_id: IDS.profile,
      type_key: 'accent',
      name: 'Sunset gradient',
      description: 'ACCENT: a gradient from coral (#FF5F6D) to amber (#FFC371).',
      hint: null,
      status: 'ready',
      created_at: NOW,
      updated_at: NOW,
      reference_count: 0,
      label: { en: 'Sunset gradient', ru: 'Закатный градиент' },
      family: null,
      when_to_use: null,
      explanation: null,
      colours: ['#FF5F6D', '#FFC371'],
      sample: null,
      set_key: 'accent-grad-sunset',
      origin: 'set',
    })
    backend.answer('cover_view', () =>
      builtView({ palette: [{ id: 'fact-pink', name: 'Hot pink', color: '#FF2E63' }] }),
    )
    await openCover(IDS.audio, en.cover.ground.title)

    expect(screen.getByRole('list', { name: en.cover.accent.fromChannel })).toBeInTheDocument()
    fireEvent.click(
      within(screen.getByRole('list', { name: en.cover.accent.fromDictionary })).getByRole(
        'button',
        { name: 'Sunset gradient · #FF5F6D → #FFC371' },
      ),
    )

    await waitFor(() => expect(sent()).toHaveLength(1))
    // With its own words of what it is (v0.207), for the prompt to say.
    expect(sent()[0]?.accent).toEqual({
      name: 'Sunset gradient',
      color: '#FF5F6D',
      stops: ['#FF5F6D', '#FFC371'],
      material: 'a gradient from coral (#FF5F6D) to amber (#FFC371).',
    })
  })

  // v0.256: how the title's letters are worked is a place of its own, under
  // the lettering, filled from the treatments of the dictionary.
  it('works the title with a treatment of the dictionary, and takes it off again', async () => {
    workspace.bricks.push({
      trial_id: null,
      id: 'treatment-drips',
      profile_id: IDS.profile,
      type_key: 'treatment',
      name: 'Brush with drips',
      description: 'TITLE TREATMENT: thick brush strokes with offset outlines and drips.',
      hint: null,
      status: 'ready',
      created_at: NOW,
      updated_at: NOW,
      reference_count: 0,
      label: null,
      family: 'paint',
      when_to_use: 'Raw, loud songs.',
      explanation: null,
      colours: ['#EFEBE3'],
      sample: 'color: #121114; text-shadow: 3px 3px 0 #FF2E63',
      set_key: null,
      origin: 'own',
    })
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio, en.cover.lettering.title)

    fireEvent.click(
      screen.getByRole('button', {
        name: en.cover.brick.change.replace('{{place}}', en.cover.treatment.title),
      }),
    )
    const list = await screen.findByRole('list', { name: en.cover.treatment.title })
    // A lettering is not a treatment: only the treatment is offered.
    expect(within(list).getAllByRole('listitem')).toHaveLength(1)
    fireEvent.click(within(list).getByRole('button', { name: /Brush with drips/ }))
    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.bricks.treatment).toBe('treatment-drips')

    // Taken off, the place is gone from the cover, not kept empty.
    fireEvent.click(
      await screen.findByRole('button', {
        name: en.cover.brick.clear.replace('{{place}}', en.cover.treatment.title),
      }),
    )
    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()[1]?.bricks).not.toHaveProperty('treatment')
  })

  it('remembers a detail switched off on this cover, the channel keeping its own', async () => {
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio, en.cover.details.title)

    fireEvent.click(screen.getByRole('switch', { name: 'A cat hides in the picture' }))

    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.details).toEqual({ 'detail-cat': false })
  })

  it('keeps the prompt on the cover when it is copied out', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio)

    fireEvent.click(screen.getByRole('button', { name: en.cover.prompt.copyAll }))

    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(writeText).toHaveBeenCalledWith(
      'FRAME: a wide 16:9 cover.\n\n---\n\nNEGATIVE: No watermark.',
    )
    expect(sent()[0]?.sent).toMatchObject({
      picture: 'FRAME: a wide 16:9 cover.',
      negative: 'No watermark.',
      typography: null,
    })
  })
})

describe('the result', () => {
  it('shows the cover apart from the candidates, and makes a candidate the cover', async () => {
    const picture = (id: string, kind: string, created_at: string): Asset => ({
      trial_id: null,
      id,
      profile_id: IDS.profile,
      work_id: IDS.audio,
      release_id: null,
      kind,
      path: `C:/media/${id}.png`,
      label: null,
      original_name: `${id}.png`,
      style_brick_id: null,
      note_id: null,
      canon_fact_id: null,
      size_bytes: 0,
      created_at,
    })
    backend.answer('list_work_assets', () => [
      picture('first', 'cover', '2026-09-01T10:00:00Z'),
      picture('second', 'candidate', '2026-09-02T10:00:00Z'),
    ])
    await openCover(IDS.audio)

    const result = await screen.findByRole('region', { name: en.cover.result.title })
    // The cover is the one shown large; the other is a press away from it
    // (v0.234), and is made the cover once it has been looked at.
    const large = (name: string) => en.picture.look.replace('{{name}}', name)
    expect(await within(result).findByText(en.cover.result.final)).toBeInTheDocument()
    expect(within(result).getByRole('button', { name: large('first.png') })).toBeInTheDocument()
    expect(within(result).queryByRole('button', { name: en.cover.result.choose })).toBeNull()

    fireEvent.click(within(result).getByRole('button', { name: 'second.png' }))
    expect(within(result).getByRole('button', { name: large('second.png') })).toBeInTheDocument()
    fireEvent.click(within(result).getByRole('button', { name: en.cover.result.choose }))

    await waitFor(() => expect(backend.argsOf('choose_cover')).toEqual([{ id: 'second' }]))
  })

  // v0.173: the dock's strip is thumbnails; a press looks at one full size,
  // the arrows walk the strip, and a candidate is made the cover from there.
  it('opens a picture full size and walks the strip from it', async () => {
    const picture = (id: string, kind: string, created_at: string): Asset => ({
      trial_id: null,
      id,
      profile_id: IDS.profile,
      work_id: IDS.audio,
      release_id: null,
      kind,
      path: `C:/media/${id}.png`,
      label: null,
      original_name: `${id}.png`,
      style_brick_id: null,
      note_id: null,
      canon_fact_id: null,
      size_bytes: 0,
      created_at,
    })
    backend.answer('list_work_assets', () => [
      picture('first', 'cover', '2026-09-01T10:00:00Z'),
      picture('second', 'candidate', '2026-09-02T10:00:00Z'),
    ])
    await openCover(IDS.audio)

    const result = await screen.findByRole('region', { name: en.cover.result.title })
    fireEvent.click(
      await within(result).findByRole('button', {
        name: en.picture.look.replace('{{name}}', 'first.png'),
      }),
    )
    const viewer = await screen.findByRole('dialog', { name: 'first.png' })
    expect(within(viewer).getByText('1 / 2')).toBeInTheDocument()
    expect(within(viewer).getByText(en.cover.result.final)).toBeInTheDocument()

    fireEvent.keyDown(viewer, { key: 'ArrowRight' })
    const next = await screen.findByRole('dialog', { name: 'second.png' })
    expect(within(next).getByText('2 / 2')).toBeInTheDocument()
    fireEvent.click(within(next).getByRole('button', { name: en.cover.result.choose }))

    await waitFor(() => expect(backend.argsOf('choose_cover')).toEqual([{ id: 'second' }]))
  })
})

// v0.173: where the title goes and at what depth, its colour, a ground of
// the cover's own colour, a frame saved as a preset, the neighbours' covers
// on the shortlist and the result looked at full size.
describe('the title and the ground', () => {
  const FRAMED = {
    layout: 'centre',
    column: 'centre',
    row: 'bottom',
    size: 'full',
    crop: 'waist',
    place: 'top',
    depth: 'middle',
  } as const

  const framed = (fields: Partial<Cover> = {}) => {
    workspace.works.find((one) => one.id === IDS.audio)!.cover = coverOf({
      scene: 'a pier at night',
      framing: { ...FRAMED },
      ...fields,
    })
  }

  it('sends the corner a title goes to and the depth it stands at', async () => {
    framed()
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio, en.cover.lettering.title)

    fireEvent.click(screen.getByRole('radio', { name: en.cover.place.bottomRight }))
    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.framing).toEqual({ ...FRAMED, place: 'bottomRight' })

    fireEvent.click(screen.getByRole('radio', { name: en.cover.place.diagonal }))
    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()[1]?.framing?.place).toBe('diagonal')

    fireEvent.click(screen.getByRole('radio', { name: en.cover.depth.back }))
    await waitFor(() => expect(sent()).toHaveLength(3))
    expect(sent()[2]?.framing?.depth).toBe('back')
  })

  it('says how the place sets the title, draws what it cuts off, and why a place moves (v0.255)', async () => {
    framed()
    backend.answer('cover_view', () =>
      builtView({
        title_rules: {
          band: 'middle',
          lines: 3,
          align: 'centre',
          cut: { top: 15, bottom: 20, left: 0, right: 0 },
        },
        scheme: {
          ...SCHEME,
          cut: [
            { x: 0, y: 0, w: 178, h: 15 },
            { x: 0, y: 80, w: 178, h: 20 },
          ],
        },
      }),
    )
    await openCover(IDS.audio, en.cover.lettering.title)

    expect(
      screen.getByText(
        'in the middle band · up to 3 lines · lines centred · cut off: top 15%, bottom 20%',
      ),
    ).toBeVisible()
    expect(document.querySelectorAll('[data-cut]')).toHaveLength(2)
    expect(
      screen.getByText(
        en.cover.titleRules.bandSet.replace('{{band}}', en.editor.coverTitleBands.middle),
      ),
    ).toBeVisible()
  })

  it('says nothing of a title the frame alone places', async () => {
    framed()
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio, en.cover.lettering.title)
    expect(screen.queryByTitle(en.cover.titleRules.hint)).toBeNull()
    expect(screen.queryByText(/moves there/)).toBeNull()
  })

  it('shuts the depth behind the subject on a picture of nobody', async () => {
    framed({ staging: { subject: 'none', disc: false, ground: 'palette' } })
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio, en.cover.lettering.title)

    expect(screen.getByRole('radio', { name: en.cover.depth.back })).toHaveAttribute(
      'data-disabled',
    )
  })

  it('letters the title in a colour of the channel when its own colour is asked for', async () => {
    framed()
    backend.answer('cover_view', () =>
      builtView({ palette: [{ id: 'fact-gold', name: 'Gold', color: '#D4AF37' }] }),
    )
    await openCover(IDS.audio, en.cover.lettering.title)

    fireEvent.click(screen.getByRole('radio', { name: en.cover.titleColour.colour }))
    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.lettering.colour).toEqual({
      kind: 'colour',
      name: 'Gold',
      color: '#D4AF37',
      stops: [],
    })

    fireEvent.click(screen.getByRole('radio', { name: en.cover.titleColour.harmonious }))
    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()[1]?.lettering.colour).toEqual({ kind: 'harmonious' })
  })

  it('keeps a colour of the channel as a ground of the cover, with no brick', async () => {
    framed()
    backend.answer('cover_view', () =>
      builtView({ palette: [{ id: 'fact-teal', name: 'Deep teal', color: '#0F4C5C' }] }),
    )
    await openCover(IDS.audio, en.cover.ground.title)

    fireEvent.click(
      within(screen.getByRole('list', { name: en.cover.ground.fromChannel })).getByRole('button', {
        name: 'Deep teal · #0F4C5C',
      }),
    )
    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]?.bricks.background).toEqual({
      name: 'Deep teal',
      color: '#0F4C5C',
      stops: [],
    })
  })

  it('saves the frame as it stands as a preset of the dictionary', async () => {
    framed()
    backend.answer('cover_view', () => builtView())
    backend.answer('create_style_brick', ({ brick }) => ({
      id: 'brick-preset',
      ...(brick as object),
    }))
    await openCover(IDS.audio, en.cover.framing.title)

    fireEvent.click(screen.getByRole('button', { name: en.cover.framing.savePreset }))
    fireEvent.change(screen.getByRole('textbox', { name: en.cover.framing.presetName }), {
      target: { value: 'Small figure, title on top' },
    })
    fireEvent.click(screen.getByRole('button', { name: en.cover.framing.presetSave }))

    await waitFor(() => expect(backend.argsOf('create_style_brick')).toHaveLength(1))
    expect(backend.argsOf('create_style_brick')[0]).toEqual({
      brick: { type_key: 'composition', name: 'Small figure, title on top', framing: FRAMED },
    })
  })

  it('offers a saved frame after the layouts and presses it when the frame is it', async () => {
    framed()
    backend.answer('cover_view', () =>
      builtView({
        layouts: [
          ...builtView().layouts,
          {
            framing: { ...FRAMED },
            scheme: SCHEME,
            preset: { id: 'brick-preset', name: 'Pier at night', label: null, favorite: false },
          },
        ],
      }),
    )
    await openCover(IDS.audio, en.cover.framing.title)

    expect(screen.getByRole('button', { name: 'Pier at night' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    expect(screen.queryByRole('button', { name: en.cover.framing.savePreset })).toBeNull()
  })

  it('names a frame a pack shipped in the language of the window', async () => {
    framed()
    backend.answer('cover_view', () =>
      builtView({
        layouts: [
          ...builtView().layouts,
          {
            framing: { ...FRAMED, size: 'large' },
            scheme: SCHEME,
            preset: {
              id: 'brick-pack-frame',
              name: 'stored name',
              label: { en: 'Dead centre', ru: 'Russian name' },
              favorite: false,
            },
          },
        ],
      }),
    )
    await openCover(IDS.audio, en.cover.framing.title)

    expect(await screen.findByRole('button', { name: 'Dead centre' })).toBeVisible()
    expect(screen.queryByRole('button', { name: 'stored name' })).toBeNull()
  })

  it('takes a neighbour’s cover from the shortlist', async () => {
    backend.answer('cover_board', () => ({
      format: '16:9',
      ideas: [
        {
          idea: {
            id: 'idea-star',
            profile_id: IDS.profile,
            work_id: IDS.audio,
            source: 'ai',
            from_work_id: null,
            angle: '',
            headline: 'Lanterns at dawn',
            concept: coverOf({ idea: 'Lanterns', scene: 'lanterns at dawn' }),
            verdict: 'star',
            proposal_message_id: null,
            created_at: '2026-09-20T10:00:00Z',
            updated_at: '2026-09-20T10:00:00Z',
          },
          look: {
            scheme: null,
            layout: null,
            style: null,
            background: null,
            mark: null,
            heroes: [],
            layers: [],
            subject: null,
            disc: false,
            ground: null,
          },
          from_title: null,
          picture: null,
        },
      ],
      siblings: [
        {
          work_id: 'work-clip',
          title: 'Paper Lanterns - clip',
          kind: 'video',
          concept: coverOf({ idea: 'The clip’s cover', scene: 'a lantern over a river' }),
          look: {
            scheme: null,
            layout: null,
            style: null,
            background: null,
            mark: null,
            heroes: [],
            layers: [],
            subject: null,
            disc: false,
            ground: null,
          },
          picture: null,
        },
      ],
    }))
    backend.answer('take_sibling_cover', () => workspace.works.find((one) => one.id === IDS.audio))
    await openCover(IDS.audio)

    const strip = await screen.findByRole('navigation', { name: en.ideas.shortlist })
    fireEvent.click(within(strip).getByRole('button', { name: 'Paper Lanterns - clip' }))
    await waitFor(() =>
      expect(backend.argsOf('take_sibling_cover')).toEqual([
        { workId: IDS.audio, siblingId: 'work-clip' },
      ]),
    )
  })
})

// v0.146: the constructor under the card's header had half a laptop's
// screen. The shortlist folds to one line, and the constructor takes the
// whole window the way the text does.
describe('room for the constructor', () => {
  const starred = (id: string, headline: string, concept: Cover): IdeaCard => ({
    idea: {
      id,
      profile_id: IDS.profile,
      work_id: IDS.audio,
      source: 'ai',
      from_work_id: null,
      angle: '',
      headline,
      concept,
      verdict: 'star',
      proposal_message_id: null,
      created_at: '2026-09-20T10:00:00Z',
      updated_at: '2026-09-20T10:00:00Z',
    },
    look: {
      scheme: null,
      layout: null,
      style: null,
      background: null,
      mark: null,
      heroes: [],
      layers: [],
      subject: null,
      disc: false,
      ground: null,
    },
    from_title: null,
    picture: null,
  })

  it('keeps the shortlist as squares beside the button that takes the window', async () => {
    const cover = workspace.works.find((one) => one.id === IDS.audio)!.cover
    const picture = { id: 'made', path: 'C:/space/media/made.png' } as Asset
    backend.answer('cover_board', () => ({
      format: '16:9',
      ideas: [
        starred('built', 'Lanterns at dawn', cover),
        {
          ...starred(
            'other',
            'A pier at night',
            coverOf({ idea: 'A pier', scene: 'a pier at night' }),
          ),
          picture,
        },
      ],
      siblings: [],
    }))
    backend.answer('take_idea', () => workspace.works.find((one) => one.id === IDS.audio))
    await openCover(IDS.audio)

    const strip = await screen.findByRole('navigation', { name: en.ideas.shortlist })
    const [built, other] = within(strip).getAllByRole('button')
    // The one the cover is built from is pressed, and pressing it is nothing.
    expect(built).toHaveAccessibleName('Lanterns at dawn')
    expect(built).toHaveAttribute('aria-pressed', 'true')
    expect(built).toHaveTextContent('1')
    fireEvent.click(built!)
    // An idea a picture was made of is that picture, with no number on it.
    expect(other).toHaveAccessibleName('A pier at night')
    expect(other).toHaveTextContent('')
    expect(other!.querySelector('img')).not.toBeNull()
    fireEvent.click(other!)
    await waitFor(() => expect(backend.argsOf('take_idea')).toEqual([{ id: 'other' }]))

    // On the whole window it stands beside the same button.
    fireEvent.click(screen.getByRole('button', { name: en.cover.stage }))
    expect(await screen.findAllByRole('navigation', { name: en.ideas.shortlist })).toHaveLength(1)
  })

  it('keeps one section of the column open', async () => {
    await openCover(IDS.audio)
    // The idea is the section open until another is.
    expect(screen.getByRole('textbox', { name: en.cover.idea.title })).toBeInTheDocument()
    await openSection(en.cover.hero.title)
    // Opening it shut the one before, which says what is written in it.
    expect(screen.queryByRole('textbox', { name: en.cover.idea.title })).toBeNull()
    expect(localStorage.getItem('kilna.open')).toContain('cover.hero')
  })

  it('is one line of the prompt until it is asked for, and one scroll with the result', async () => {
    backend.answer('cover_view', () => builtView())
    await openCover(IDS.audio)
    expect(screen.getByText('FRAME: a wide 16:9 cover.')).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: en.cover.prompt.part.negative })).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: en.cover.prompt.show }))
    const negative = screen.getByRole('region', { name: en.cover.prompt.part.negative })
    expect(within(negative).getByText('No watermark.')).toBeInTheDocument()
    // In the same scroll as what came back, with no region of its own.
    const scroll = negative.closest('[class~="@container"]')
    expect(scroll).not.toBeNull()
    expect(
      screen.getByRole('region', { name: en.cover.result.title }).closest('[class~="@container"]'),
    ).toBe(scroll)

    fireEvent.click(screen.getByRole('button', { name: en.cover.prompt.hide }))
    expect(screen.queryByRole('region', { name: en.cover.prompt.part.negative })).toBeNull()
  })

  it('takes the whole window and comes back on Escape', async () => {
    await openCover(IDS.audio)

    fireEvent.click(screen.getByRole('button', { name: en.cover.stage }))

    expect(screen.getByText(en.versions.stageHint)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.cover.unstage })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    expect(screen.getAllByRole('region', { name: en.cover.idea.title })).toHaveLength(1)

    fireEvent.keyDown(window, { key: 'Escape' })

    await waitFor(() => expect(screen.queryByText(en.versions.stageHint)).toBeNull())
    expect(screen.getByRole('button', { name: en.cover.stage })).toBeInTheDocument()
  })
})

// v0.147, FR-10 10.4: a cover to redraw carries the mark the Catalogue
// filters by, raised and taken off from its own tab.
describe('a cover to redraw', () => {
  it('is marked from its tab, and says so until the mark is taken off', async () => {
    backend.answer('mark_works', ({ workIds, mark, raised }) => {
      for (const id of workIds as string[]) {
        const work = workspace.works.find((one) => one.id === id)!
        work.marks = raised
          ? [...work.marks, mark as string]
          : work.marks.filter((one) => one !== mark)
      }
      return { changed: (workIds as string[]).length, skipped: [] }
    })
    await openCover(IDS.audio)

    fireEvent.click(screen.getByRole('button', { name: en.cover.redrawSet }))
    await waitFor(() =>
      expect(backend.argsOf('mark_works')).toEqual([
        { workIds: [IDS.audio], mark: 'redraw-cover', raised: true },
      ]),
    )
    expect(await screen.findByText(en.cover.redraw)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: en.cover.redrawDone }))
    await waitFor(() => expect(backend.argsOf('mark_works')).toHaveLength(2))
    expect(backend.argsOf('mark_works')[1]).toEqual({
      workIds: [IDS.audio],
      mark: 'redraw-cover',
      raised: false,
    })
  })
})
