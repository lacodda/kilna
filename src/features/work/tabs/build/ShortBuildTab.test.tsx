import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import type { Plugin, ShortView, WorkPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, shortView, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

// The layers of a short are drawn on a canvas, which this window has not got:
// what is drawn is the layers' own test's to hold, and here only that they
// are laid before the builder runs.
vi.mock('@/lib/shorts/layers', () => ({
  draw: () => Promise.resolve({}),
  // Which look a frame was painted in, for a test to read off the canvas.
  paint: (canvas: HTMLCanvasElement, look: { accent: string }) => {
    canvas.dataset.accent = look.accent
  },
  pictureOf: () => Promise.reject(new Error('no pictures here')),
  layersOf: () =>
    Promise.resolve({
      placed: { ground: 'ground.png' },
      layers: [{ name: 'ground.png', bytes: [1, 2, 3] }],
    }),
}))

/*
 * The Build tab of a short (v0.168): the variant of the space's short style
 * it wears, what it is built from and what it lacks, and the build - the
 * layers laid, then kilna-plugin-cut run - with its progress.
 */

const BUILDER: Plugin = {
  executable: 'kilna-plugin-cut',
  path: 'C:/plugins/kilna-plugin-cut.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: {},
  manifest: {
    protocol_version: 1,
    name: 'cut',
    version: '0.4.0',
    description: null,
    descriptions: {},
    settings: [],
    commands: [
      {
        key: 'cut',
        label: 'Build the short',
        labels: {},
        description: null,
        descriptions: {},
        target: 'cuts',
        timeout: 1800,
      },
    ],
  },
}

let backend: Backend
let workspace: Studio
let view: ShortView
let written: WorkPatch[]

beforeEach(() => {
  workspace = studio()
  view = shortView()
  written = []
  backend = mockBackend({
    ...answersFor(workspace),
    list_plugins: () => [BUILDER],
    short_view: () => view,
    update_work: ({ id, patch }) => {
      written.push(patch as WorkPatch)
      const work = workspace.works.find((one) => one.id === id)!
      Object.assign(work, { meta: { ...work.meta, ...(patch as WorkPatch).meta } })
      return work
    },
    run_plugin: () => ({
      message: 'Built v1.mp4: 0:13',
      files: ['C:/media/shorts/s1/video/v1.mp4'],
      finished: 'C:/media/shorts/s1/video/v1.mp4',
      proposed_score: null,
      takes: [],
      pictures: 0,
      quota: null,
    }),
  })
})

const card = (name: string) => screen.getByRole('button', { name: new RegExp(`^${name}`) })
const frame = () =>
  screen.getByRole('img', { name: en.shorts.frame.replace('{{title}}', 'PAPER LANTERNS') })
const accentOf = (key: string) => view.style.variants.find((variant) => variant.key === key)!.accent
const said = (name: string) => en.shorts.inVariant.replace('{{name}}', name)
const column = (name: string) => within(screen.getByRole('region', { name }))

const open = async () => {
  const app = renderApp(`/works/${IDS.short}/build`)
  await screen.findByText(en.shorts.madeOf)
  await settled(app.client)
  return app
}

describe("a short's Build tab", () => {
  it('says what the short is built from, what it lacks and which variant it wears', async () => {
    await open()

    expect(screen.getByText(en.shorts.missing.cover)).toBeVisible()
    expect(screen.getByText(en.shorts.words.noTimings)).toBeVisible()
    expect(card(en.shorts.byCalendar)).toHaveAttribute('aria-pressed', 'true')
    expect(card(en.shorts.byCalendar)).toHaveTextContent(
      en.shorts.roundUndated.replace('{{name}}', 'Day'),
    )
    expect(column(en.shorts.sample).getByText(said('Day'))).toBeVisible()
    await waitFor(() => expect(frame().dataset.accent).toBe(accentOf('day')))
    expect(column(en.shorts.built).getByText(en.shorts.notBuilt)).toBeVisible()
    // A cover is not what stops a build: the short is built without its tail.
    expect(screen.getByRole('button', { name: en.shorts.build })).toBeEnabled()
  })

  it('does not build a short that lacks what a build cannot start without', async () => {
    view = {
      ...view,
      missing: [{ what: 'source', title: 'Paper Lanterns (clip)' }, { what: 'cover' }],
    }
    await open()

    expect(
      screen.getByText(en.shorts.missing.source.replace('{{title}}', 'Paper Lanterns (clip)')),
    ).toBeVisible()
    expect(screen.getByRole('button', { name: en.shorts.build })).toBeDisabled()
  })

  it('says the builder is not installed rather than offering a build', async () => {
    backend.answer('list_plugins', () => [])
    await open()

    expect(screen.getByText(en.shorts.noBuilder)).toBeVisible()
    expect(screen.getByRole('button', { name: en.shorts.build })).toBeDisabled()
  })

  it('lays the layers, runs the builder, shows how far it is and names the file', async () => {
    await open()

    fireEvent.click(screen.getByRole('button', { name: en.shorts.build }))
    await waitFor(() => expect(backend.argsOf('run_plugin')).toHaveLength(1))
    expect(backend.argsOf('stage_short_layers')).toEqual([
      {
        workId: IDS.short,
        placed: { ground: 'ground.png' },
        layers: [{ name: 'ground.png', bytes: [1, 2, 3] }],
      },
    ])
    const sent = backend.argsOf('run_plugin')[0]!
    expect(sent).toMatchObject({
      executable: 'kilna-plugin-cut',
      command: 'cut',
      target: 'cuts',
      id: IDS.short,
    })
    await emit('plugin-progress', { run: 'someone-else', progress: 0.9, message: 'elsewhere' })
    expect(screen.queryByText('elsewhere')).toBeNull()

    expect(
      await screen.findByText(en.plugins.madeFinished.replace('{{name}}', 'v1.mp4')),
    ).toBeVisible()
  })

  it('says the day the calendar gives a variant for', async () => {
    view = { ...view, goes_out: '2026-12-24' }
    await open()
    expect(card(en.shorts.byCalendar)).toHaveTextContent('Dec 24')
  })

  it('draws the sample in the variant picked, keeps it picked, and gives it back', async () => {
    // The view answers what the backend would after the write.
    backend.answer('short_view', () => {
      const kept = workspace.works.find((one) => one.id === IDS.short)!.meta.short_variant
      return kept === 'night'
        ? { ...view, variant: { key: 'night', label: 'Night', by_hand: true } }
        : view
    })
    const { client } = await open()
    const asked = backend.argsOf('short_view').length

    fireEvent.click(card('Night'))
    await waitFor(() => expect(frame().dataset.accent).toBe(accentOf('night')))
    expect(written[0]?.meta).toEqual({ short_variant: 'night' })
    // What the short lacks in the new look is read anew.
    await waitFor(() => expect(backend.argsOf('short_view').length).toBeGreaterThan(asked))
    await settled(client)
    expect(card('Night')).toHaveAttribute('aria-pressed', 'true')
    expect(card(en.shorts.byCalendar)).toHaveAttribute('aria-pressed', 'false')
    expect(column(en.shorts.sample).getByText(said('Night'))).toBeVisible()

    fireEvent.click(card(en.shorts.byCalendar))
    await waitFor(() => expect(frame().dataset.accent).toBe(accentOf('day')))
    expect(written[1]?.meta).toEqual({ short_variant: null })
    expect(card(en.shorts.byCalendar)).toHaveAttribute('aria-pressed', 'true')
  })

  it('says when the build and the choice have parted, and offers to rebuild', async () => {
    view = {
      ...view,
      file: 'C:/media/shorts/s1/video/v2.mp4',
      built_in: { key: 'day', label: 'Day' },
    }
    await open()
    expect(column(en.shorts.built).getByText(said('Day'))).toBeVisible()
    expect(screen.getByRole('button', { name: en.shorts.rebuild })).toBeEnabled()
    expect(screen.queryByText(/built in “Day”/)).toBeNull()

    fireEvent.click(card('Night'))
    expect(
      await screen.findByText(
        en.shorts.parted.replace('{{built}}', 'Day').replace('{{wears}}', 'Night'),
      ),
    ).toBeVisible()
    await waitFor(() =>
      expect(
        screen.getByRole('button', { name: en.shorts.rebuildIn.replace('{{name}}', 'Night') }),
      ).toBeEnabled(),
    )
  })

  it('claims nothing of a build it does not know the variant of', async () => {
    view = { ...view, file: 'C:/media/shorts/s1/video/v2.mp4' }
    await open()
    fireEvent.click(card('Night'))
    await waitFor(() => expect(written).toHaveLength(1))
    expect(await screen.findByRole('button', { name: en.shorts.rebuild })).toBeVisible()
    expect(column(en.shorts.built).queryByText(said('Day'))).toBeNull()
  })

  it('plays the newest build from its start on a press, and pauses on another', async () => {
    // Each its own: the window's player stands on the page as well.
    const going = new WeakSet<HTMLMediaElement>()
    vi.spyOn(HTMLMediaElement.prototype, 'paused', 'get').mockImplementation(function (
      this: HTMLMediaElement,
    ) {
      return !going.has(this)
    })
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function (
      this: HTMLMediaElement,
    ) {
      going.add(this)
      fireEvent.play(this)
      return Promise.resolve()
    })
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(function (
      this: HTMLMediaElement,
    ) {
      going.delete(this)
      fireEvent.pause(this)
    })
    vi.spyOn(HTMLMediaElement.prototype, 'duration', 'get').mockReturnValue(42)
    view = { ...view, file: 'C:/media/shorts/s1/video/v2.mp4' }
    await open()

    const video = screen.getByLabelText<HTMLVideoElement>(
      en.shorts.builtFile.replace('{{name}}', 'v2.mp4'),
    )
    fireEvent.loadedMetadata(video)
    expect(video.currentTime).toBe(1)
    expect(screen.getByText('0:42')).toBeVisible()

    fireEvent.click(screen.getByRole('button', { name: 'Play v2.mp4' }))
    expect(video.currentTime).toBe(0)
    fireEvent.click(screen.getByRole('button', { name: 'Pause v2.mp4' }))
    expect(video.paused).toBe(true)

    // Taken up where it was left, not from the start.
    video.currentTime = 7
    fireEvent.timeUpdate(video)
    fireEvent.click(screen.getByRole('button', { name: 'Play v2.mp4' }))
    expect(video.currentTime).toBe(7)
    expect(screen.getByText('0:07 / 0:42')).toBeVisible()
    vi.restoreAllMocks()
  })
})
