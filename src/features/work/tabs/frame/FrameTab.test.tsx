import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Frame, FrameView, Framing, WorkPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { openSection } from '@/test/sections'
import { answersFor, coverOf, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The Frame tab (v0.86): the still and the loop an audio release plays
 * under. Every change sends the whole frame; the prompts on the right are the
 * backend's, each copied on its own.
 */

let backend: Backend
let workspace: Studio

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
  })
})

afterEach(() => {
  localStorage.removeItem('kilna.open')
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** The frame as the studio holds it before a test changes anything. */
const STORED: Frame = studio().works.find((work) => work.id === IDS.audio)!.frame

async function openFrame() {
  const { client } = renderApp(`/works/${IDS.audio}/frame`)
  await screen.findByRole('textbox', { name: en.frame.still })
  await settled(client)
  return client
}

/** The frames sent, oldest first. */
const sent = () =>
  backend.argsOf('update_work').map((args) => (args.patch as WorkPatch).frame as Frame)

describe('an edit of the frame', () => {
  it('sends the whole frame with the text changed, on blur, and only when it changed', async () => {
    await openFrame()
    const still = screen.getByRole('textbox', { name: en.frame.still })

    // Through the box and out again: nothing was written.
    fireEvent.focus(still)
    fireEvent.blur(still)
    expect(backend.argsOf('update_work')).toEqual([])

    fireEvent.change(still, { target: { value: 'a lantern caught in reeds' } })
    // Typing writes nothing yet: a save per keystroke writes half-words.
    expect(backend.argsOf('update_work')).toEqual([])
    fireEvent.blur(still)

    await waitFor(() => expect(sent()).toEqual([{ ...STORED, still: 'a lantern caught in reeds' }]))
    expect(backend.argsOf('update_work')[0]!.id).toBe(IDS.audio)
  })

  it('sends a switch and a length at once, each over the change before it', async () => {
    const client = await openFrame()
    await openSection(en.frame.loop)

    fireEvent.click(screen.getByRole('checkbox', { name: en.frame.stillCamera }))
    await waitFor(() => expect(sent()).toHaveLength(1))
    await settled(client)
    fireEvent.click(screen.getByRole('radio', { name: '8 s' }))

    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()).toEqual([
      { ...STORED, still_camera: false },
      { ...STORED, still_camera: false, seconds: 8 },
    ])
  })

  it('keeps two switches pressed in a row, the second carrying the first', async () => {
    await openFrame()
    await openSection(en.frame.loop)

    fireEvent.click(screen.getByRole('checkbox', { name: en.frame.stillCamera }))
    fireEvent.click(screen.getByRole('checkbox', { name: en.frame.seamless }))

    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()[1]).toEqual({ ...STORED, still_camera: false, seamless: false })
  })

  it('shows a length it does not offer as the one chosen', async () => {
    workspace.works.find((work) => work.id === IDS.audio)!.frame.seconds = 5
    await openFrame()
    await openSection(en.frame.loop)

    const length = screen.getByRole('radiogroup', { name: en.frame.length })
    expect(
      within(length)
        .getAllByRole('radio')
        .map((one) => one.textContent),
    ).toEqual(['4 s', '5 s', '6 s', '8 s', '10 s'])
    expect(within(length).getByRole('radio', { name: '5 s' })).toHaveAttribute(
      'aria-checked',
      'true',
    )
  })
})

describe("the frame's prompts", () => {
  it('are the three blocks the backend writes, when they are asked for', async () => {
    await openFrame()

    // One line until it is asked for (v0.234): nobody reads it on its way.
    expect(screen.queryByRole('group', { name: en.frame.prompts })).toBeNull()
    const line = screen.getByRole('button', { name: en.cover.prompt.show })
    expect(
      within(line).getByText('a paper lantern on dark water at dusk, seen from above'),
    ).toBeInTheDocument()
    fireEvent.click(line)
    const panel = screen.getByRole('group', { name: en.frame.prompts })
    const still = within(panel).getByRole('region', { name: en.frame.prompt.still })
    expect(
      within(still).getByText('a paper lantern on dark water at dusk, seen from above'),
    ).toBeInTheDocument()
    const loop = within(panel).getByRole('region', { name: en.frame.prompt.loop })
    expect(
      within(loop).getByText('LOOP (6 s): the lantern turns slowly on the current.'),
    ).toBeInTheDocument()
    const negative = within(panel).getByRole('region', { name: en.frame.prompt.negative })
    expect(within(negative).getByText('no people')).toBeInTheDocument()
  })

  it('are each copied on their own', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    await openFrame()

    const name = en.frame.copy.replace('{{part}}', en.frame.prompt.loop)
    fireEvent.click(await screen.findByRole('button', { name }))

    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith(
        'LOOP (6 s): the lantern turns slowly on the current.',
      ),
    )
  })

  it('are asked for again once the frame is saved', async () => {
    const client = await openFrame()
    const before = backend.argsOf('frame_view').length
    await openSection(en.frame.loop)
    fireEvent.click(screen.getByRole('button', { name: en.cover.prompt.show }))

    const motion = screen.getByRole('textbox', { name: en.frame.motion })
    fireEvent.change(motion, { target: { value: 'the reeds sway' } })
    fireEvent.blur(motion)

    await waitFor(() => expect(sent()).toHaveLength(1))
    await settled(client)
    expect(backend.argsOf('frame_view').length).toBeGreaterThan(before)
    expect(await screen.findByText('LOOP (6 s): the reeds sway.')).toBeInTheDocument()
  })
})

describe('where the still comes from', () => {
  it('is the still as written for a frame written before the constructor, until told otherwise', async () => {
    await openFrame()
    await openSection(en.frame.source.title)

    const source = screen.getByRole('radiogroup', { name: en.frame.source.title })
    expect(within(source).getByRole('radio', { name: en.frame.source.own })).toHaveAttribute(
      'aria-checked',
      'true',
    )
    fireEvent.click(within(source).getByRole('radio', { name: en.frame.source.cover }))

    await waitFor(() => expect(sent()).toEqual([{ ...STORED, built: true }]))
  })

  it("is built from the cover, drawn in the cover's frame, the written still as its own words", async () => {
    backend.answer('frame_view', () => ({
      prompts: {
        still: 'FRAME: a wide 16:9 video frame that stays on screen for the whole track.',
        loop: 'LOOP (6 s): the lantern turns slowly on the current.',
        negative: 'No text, no title, no logos, no watermark, no frame or border.',
      },
      from_cover: true,
      format: '16:9',
      scheme: {
        width: 177.78,
        height: 100,
        colours: { background: '#EFEBE3', figure: '#57525F', ink: '#121114', accent: '#9D9A94' },
        shapes: [],
        hero: { x: 0, y: 0, w: 10, h: 10 },
        cut: [],
        zones: [],
        mark: null,
      },
      layouts: [],
      details: [],
      problems: [],
    }))
    workspace.works.find((work) => work.id === IDS.audio)!.frame.built = true
    const { client } = renderApp(`/works/${IDS.audio}/frame`)
    await openSection(en.frame.ownWords)
    await screen.findByRole('textbox', { name: en.frame.ownWords })
    await settled(client)

    expect(screen.getByText(en.frame.shape.replace('{{format}}', '16:9'))).toBeInTheDocument()
    expect(screen.getByRole('img', { name: en.cover.schemeLabel })).toBeInTheDocument()
    expect(screen.queryByRole('textbox', { name: en.frame.still })).toBeNull()
  })
})

describe('a frame built from a framed cover (v0.174)', () => {
  const FRAMED: Framing = {
    layout: 'masthead',
    column: 'centre',
    row: 'middle',
    size: 'large',
    crop: 'bust',
    place: 'top',
    depth: 'back',
  }
  const BUILT: FrameView = {
    prompts: { still: 'FRAME: built.', loop: 'LOOP (6 s): still.', negative: '' },
    from_cover: true,
    format: '16:9',
    scheme: null,
    layouts: [],
    details: [],
    problems: [],
    palette: [{ id: 'pc-gold', name: 'Lantern gold', color: '#F2C14E' }],
  }

  async function openBuilt(frame: Partial<Frame> = {}) {
    const work = workspace.works.find((one) => one.id === IDS.audio)!
    work.cover = coverOf({
      framing: FRAMED,
      staging: { subject: 'object', disc: false, ground: 'palette' },
      accent: { name: 'river teal', color: '#2A9D8F', stops: [] },
    })
    Object.assign(work.frame, { built: true, ...frame })
    backend.answer('frame_view', () => BUILT)
    const { client } = renderApp(`/works/${IDS.audio}/frame`)
    await screen.findByRole('region', { name: en.frame.ownWords })
    await settled(client)
    return { client, stored: { ...work.frame } }
  }

  it("can have no built frame at all, and go back to the cover's", async () => {
    const { client, stored } = await openBuilt()
    const framing = screen.getByRole('region', { name: en.frame.framing.title })
    fireEvent.click(within(framing).getByRole('button', { name: en.cover.framing.none }))
    await waitFor(() => expect(sent()).toEqual([{ ...stored, framing: 'none' }]))
    await settled(client)

    expect(within(framing).getByText(en.frame.framing.noneHint)).toBeInTheDocument()
    expect(within(framing).getByRole('button', { name: en.cover.framing.none })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    fireEvent.click(within(framing).getByRole('button', { name: en.frame.framing.backToCover }))
    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()[1]!.framing).toBeNull()
  })

  it("says the frame of a thing in a thing's words", async () => {
    await openBuilt()
    const framing = screen.getByRole('region', { name: en.frame.framing.title })
    expect(within(framing).getByText(en.cover.framing.whereThing)).toBeInTheDocument()
    expect(within(framing).getByText(en.cover.framing.cropThing)).toBeInTheDocument()
    expect(within(framing).queryByText(en.cover.framing.where)).toBeNull()
  })

  it("takes an accent of its own from the channel's palette, and gives it back", async () => {
    const { client, stored } = await openBuilt()
    const ground = await openSection(en.frame.ground.title)
    expect(within(ground).getByText(en.frame.ground.accentAsCover)).toBeInTheDocument()
    fireEvent.click(
      within(ground)
        .getAllByRole('button', { name: /Lantern gold/ })
        .at(-1)!,
    )
    await waitFor(() => expect(sent()).toHaveLength(1))
    expect(sent()[0]).toMatchObject({ ...stored, accent: { color: '#F2C14E' } })
    await settled(client)

    fireEvent.click(within(ground).getByRole('button', { name: en.frame.framing.backToCover }))
    await waitFor(() => expect(sent()).toHaveLength(2))
    // Absent on the wire, which is the cover's: `undefined` is not written.
    expect(JSON.parse(JSON.stringify(sent()[1]))).not.toHaveProperty('accent')
  })

  it("stands its accent on a disc of its own, apart from the cover's (v1.36)", async () => {
    await openBuilt()
    const ground = await openSection(en.frame.ground.title)
    fireEvent.click(
      within(ground)
        .getAllByRole('button', { name: /Lantern gold/ })
        .at(-1)!,
    )
    await waitFor(() => expect(sent()).toHaveLength(1))
    const disc = await within(ground).findByRole('switch', { name: en.cover.accent.disc })
    expect(disc).not.toBeChecked()
    fireEvent.click(disc)
    await waitFor(() => expect(sent()).toHaveLength(2))
    expect(sent()[1]).toMatchObject({ disc: true })
  })
})
