import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import type { WorkPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, simpleVideoPlugin, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The Build tab (v0.149, FR-15): a work that goes out itself has it while
 * the simple-video plugin is installed and on; the timeline set on it is
 * written to the work's `simple_video` after a pause, and "Render the
 * video" runs the plugin's render.
 */

let backend: Backend
let workspace: Studio
let written: WorkPatch[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  written = []
  backend = mockBackend({
    ...answersFor(workspace),
    list_plugins: () => [simpleVideoPlugin()],
    build_sources: () => ({
      picture: 'C:/media/cover.png',
      looped: false,
      track: 'C:/media/mix.wav',
    }),
    update_work: ({ id, patch }) => {
      written.push(patch as WorkPatch)
      const work = workspace.works.find((one) => one.id === id)!
      Object.assign(work, { meta: { ...work.meta, ...(patch as WorkPatch).meta } })
      return work
    },
    run_plugin: () => ({
      message: 'Rendered Song.mp4: 3:21',
      meta: {},
      files: ['C:/media/Song.mp4'],
      finished: null,
      proposed_score: null,
      takes: [],
      pictures: 0,
      quota: null,
    }),
  })
})

afterEach(() => {
  vi.useRealTimers()
})

describe('the Build tab', () => {
  it('stands on a work that goes out itself while the renderer is on', async () => {
    const { client } = renderApp(`/works/${IDS.video}/overview`)
    await settled(client)
    expect(
      await screen.findByRole('link', { name: new RegExp(en.card.tab.build) }),
    ).toBeInTheDocument()
  })

  it('writes the timeline after a pause, and renders by the plugin', async () => {
    const { client } = renderApp(`/works/${IDS.video}/build`)
    await settled(client)
    const leadIn = await screen.findByRole('textbox', { name: en.build.leadIn })
    fireEvent.change(leadIn, { target: { value: '2' } })
    fireEvent.blur(leadIn)
    await waitFor(() => expect(written.at(-1)?.meta?.simple_video).toEqual({ lead_in: 2 }), {
      timeout: 3000,
    })

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: en.build.render }))
    })
    await waitFor(() =>
      expect(backend.argsOf('run_plugin')[0]).toMatchObject({
        executable: 'kilna-plugin-simple-video',
        command: 'render',
        target: 'work',
        id: IDS.video,
      }),
    )
  })

  // v0.176: a fade is set on the track itself, by a handle that is also a
  // slider - not by a number typed in a box.
  it('sets a fade by its handle on the track, and gives it back by a double click', async () => {
    const work = workspace.works.find((one) => one.id === IDS.video)!
    work.meta = { ...work.meta, simple_video: { trim_end: 100 } }
    const { client } = renderApp(`/works/${IDS.video}/build`)
    await settled(client)
    const fromBlack = await screen.findByRole('slider', { name: en.build.videoFadeIn })
    fireEvent.keyDown(fromBlack, { key: 'ArrowRight' })
    fireEvent.keyDown(fromBlack, { key: 'ArrowRight', shiftKey: true })
    await waitFor(
      () =>
        expect(written.at(-1)?.meta?.simple_video).toEqual({ trim_end: 100, video_fade_in: 1.1 }),
      { timeout: 3000 },
    )
    fireEvent.doubleClick(screen.getByRole('slider', { name: en.build.videoFadeIn }))
    await waitFor(() => expect(written.at(-1)?.meta?.simple_video).toEqual({ trim_end: 100 }), {
      timeout: 3000,
    })
  })

  // v0.180: a track the window cannot decode still has its length - the
  // file's own - so the timeline is laid on the whole of it.
  it('lays the timeline on the length the file says when it cannot be decoded', async () => {
    backend.answer('track_length', () => 187.4)
    const { client } = renderApp(`/works/${IDS.video}/build`)
    await settled(client)
    const end = await screen.findByRole('textbox', { name: en.build.trimEnd })
    await waitFor(() => expect(end).toHaveAttribute('placeholder', '3:07.4'))
    expect(backend.argsOf('track_length')[0]).toEqual({ path: 'C:/media/mix.wav' })
  })

  it('takes the gain the measure says brings the track to the loudness set', async () => {
    backend.answer('run_plugin', () => ({
      message: null,
      meta: { audio_loudness: { gain_to_target: -3.5 } },
      files: [],
      finished: null,
      proposed_score: null,
      takes: [],
      pictures: 0,
      quota: null,
    }))
    const { client } = renderApp(`/works/${IDS.video}/build`)
    await settled(client)
    await act(async () => {
      fireEvent.click(await screen.findByRole('button', { name: en.build.optimal }))
    })
    expect(backend.argsOf('run_plugin')[0]).toMatchObject({ command: 'analyze_audio' })
    await waitFor(() => expect(written.at(-1)?.meta?.simple_video).toEqual({ gain_db: -3.5 }), {
      timeout: 3000,
    })
  })
})
