import { beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, simpleVideoPlugin, studio } from '@/test/workspace'
import { keepTimeline, laid, type TimelinePreset } from '@/features/work/tabs/build/presets'
import en from '@/i18n/locales/en.json'

vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: vi.fn(({ title }: { title: string }) =>
    Promise.resolve(title.startsWith('Choose a picture') ? 'C:/media/sky.png' : 'C:/media/mix.wav'),
  ),
  // A name given without its ending, as a save dialog may hand one back.
  save: vi.fn(() => Promise.resolve('C:/out/Mix')),
}))

/*
 * The Tools screen's simple video (v0.176, FR-15): a picture and a track from
 * disk that belong to no work, the timeline set for them, measured and
 * rendered by the simple-video plugin into the file chosen.
 */

const RENDERED = {
  message: 'Rendered Mix.mp4: 3:21',
  meta: {},
  files: ['C:/out/Mix.mp4'],
  finished: null,
  proposed_score: null,
  takes: [],
  pictures: 0,
  quota: null,
}

let backend: Backend

beforeEach(() => {
  backend = mockBackend({
    ...answersFor(studio()),
    list_plugins: () => [simpleVideoPlugin()],
    run_plugin_on_files: ({ command }) =>
      command === 'analyze_audio'
        ? {
            ...RENDERED,
            message: null,
            files: [],
            meta: { audio_loudness: { gain_to_target: -2 } },
          }
        : RENDERED,
  })
})

describe('the simple video from files', () => {
  it('measures and renders a picture and a track from disk into the file chosen', async () => {
    const { client } = renderApp('/tools')
    await settled(client)

    fireEvent.click(await screen.findByRole('button', { name: en.tools.simpleVideo.choosePicture }))
    expect(await screen.findByText('sky.png')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: en.tools.simpleVideo.chooseTrack }))
    expect(await screen.findByText('mix.wav')).toBeInTheDocument()
    // Nothing is rendered until it is said where the video goes.
    expect(screen.getByRole('button', { name: en.build.render })).toBeDisabled()
    fireEvent.click(screen.getByRole('button', { name: en.tools.simpleVideo.chooseFile }))
    expect(await screen.findByText('C:/out/Mix.mp4')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('radio', { name: '9:16' }))
    fireEvent.click(screen.getByRole('radio', { name: en.build.fits.blur }))

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: en.build.optimal }))
    })
    await waitFor(() => expect(backend.argsOf('run_plugin_on_files')).toHaveLength(1))
    // A measure puts nothing anywhere.
    expect(backend.argsOf('run_plugin_on_files')[0]).toMatchObject({
      command: 'analyze_audio',
      files: { track: 'C:/media/mix.wav', into: null },
    })

    await waitFor(() => expect(screen.getByRole('button', { name: en.build.render })).toBeEnabled())
    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: en.build.render }))
    })
    await waitFor(() => expect(backend.argsOf('run_plugin_on_files')).toHaveLength(2))
    expect(backend.argsOf('run_plugin_on_files')[1]).toMatchObject({
      executable: 'kilna-plugin-simple-video',
      command: 'render',
      language: 'en',
      files: {
        picture: 'C:/media/sky.png',
        track: 'C:/media/mix.wav',
        meta: { simple_video: { gain_db: -2, aspect: '9:16', fit: 'blur' } },
        into: { kind: 'file', path: 'C:/out/Mix.mp4' },
      },
    })
  })
})

describe('a timeline kept as a template (v1.36)', () => {
  it('lays the frame, the holds and the fades, and leaves the trim and the gain', () => {
    keepTimeline('Tall loop', {
      aspect: '9:16',
      fit: 'blur',
      tail: 2,
      trim_start: 12,
      gain_db: -3,
    })
    const [kept] = JSON.parse(localStorage.getItem('kilna.timelinePresets')!) as TimelinePreset[]
    expect(kept).toEqual({ name: 'Tall loop', line: { aspect: '9:16', fit: 'blur', tail: 2 } })
    // A fade set by hand goes back to the settings; the trim is the track's.
    expect({ trim_start: 5, video_fade_in: 4, ...laid(kept!) }).toEqual({
      trim_start: 5,
      video_fade_in: undefined,
      aspect: '9:16',
      fit: 'blur',
      tail: 2,
    })
  })

  it('is offered by name in the editor', async () => {
    keepTimeline('Tall loop', { aspect: '9:16', fit: 'blur' })
    const { client } = renderApp('/tools')
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: en.build.presets.title }))
    fireEvent.click((await screen.findAllByRole('menuitem', { name: 'Tall loop' }))[0]!)
    await waitFor(() => expect(screen.getByRole('radio', { name: '9:16' })).toBeChecked())
  })
})

describe('the simple video without its plugin', () => {
  it('says so in the list and leads to where the plugin is turned on (v0.197)', async () => {
    backend.answer('list_plugins', () => [])
    const { client } = renderApp('/tools')
    await settled(client)

    expect(await screen.findByText(en.build.noRenderer)).toBeInTheDocument()
    expect(screen.getByText(en.tools.pluginOff)).toBeInTheDocument()
    expect(screen.queryByText(en.tools.simpleVideo.hint)).toBeNull()

    const way = screen.getByRole('link', { name: en.plugins.openSettings })
    expect(way).toHaveAttribute('href', '/settings/plugins')
    fireEvent.click(way)
    await waitFor(() => expect(screen.queryByText(en.build.noRenderer)).toBeNull())
  })
})
