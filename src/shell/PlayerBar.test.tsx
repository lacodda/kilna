import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { CloudMark, WorkFile } from '@/lib/api/types'
import { playTrack } from '@/lib/player'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The window's player (v1.33, ADR 0188): what a card starts goes on when the
 * card is left, says whose it is, and is stopped from any screen.
 */

const FOLDER = 'D:/media/songs/harbour-lights'

const sound = (name: string): WorkFile => ({
  key: name,
  path: `${FOLDER}/${name}`,
  name,
  lies: 'folder',
  relative: name,
  size: 1024,
  modified: NOW,
  missing: false,
  roles: [],
  also: [],
})
const away = (name: string): CloudMark => ({
  path: `${FOLDER}/${name}`,
  relative: name,
  size: 1024,
  standing: 'onlyThere',
})

let backend: Backend
let files: WorkFile[]
let marks: CloudMark[]
let paused = true

const say = (text: string, values: Record<string, string>) =>
  Object.entries(values).reduce((said, [key, value]) => said.replace(`{{${key}}}`, value), text)
const play = (name: string) => say(en.player.play, { name })
const bar = () => screen.findByRole('region', { name: en.player.title })
const noBar = () => screen.queryByRole('region', { name: en.player.title })

beforeEach(() => {
  paused = true
  files = [sound('mix.wav')]
  marks = []
  vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => undefined)
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function (
    this: HTMLMediaElement,
  ) {
    paused = false
    this.dispatchEvent(new Event('play'))
    return Promise.resolve()
  })
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(function (
    this: HTMLMediaElement,
  ) {
    if (paused) return
    paused = true
    this.dispatchEvent(new Event('pause'))
  })
  backend = mockBackend({
    ...answersFor(studio()),
    work_files: () => ({
      folder: {
        state: 'found',
        root: 'D:/media',
        path: FOLDER,
        files: [],
        truncated: false,
        file: { state: 'noFolder' },
      },
      files,
      truncated: false,
    }),
    work_cloud: () => ({ on: marks.length > 0, marks }),
    cloud_transfers: () => [],
    cloud_fetch: () => ({ count: 1, bytes: 1024, skipped: [] }),
  })
})
afterEach(() => vi.restoreAllMocks())

describe('the window player', () => {
  it('goes on when the card is left, and its name leads back', async () => {
    const { client } = renderApp(`/works/${IDS.song}/text`)
    fireEvent.click(await screen.findByRole('button', { name: play('mix.wav') }))
    const player = await bar()
    expect(within(player).getByText('mix.wav')).toBeVisible()
    expect(within(player).getByRole('button', { name: en.player.pause })).toBeVisible()

    fireEvent.click(screen.getByRole('link', { name: new RegExp(`^${en.nav.calendar}`) }))
    await waitFor(() => expect(screen.queryByRole('tab')).toBeNull())
    await settled(client)
    expect(paused).toBe(false)

    const back = within(await bar()).getByRole('link')
    expect(back).toHaveAttribute('href', `/works/${IDS.song}`)
    fireEvent.click(back)
    expect(await screen.findAllByRole('button', { name: en.player.pause })).toHaveLength(2)

    fireEvent.click(screen.getByRole('button', { name: en.player.close }))
    expect(noBar()).toBeNull()
    expect(paused).toBe(true)
  })

  it('answers a space anywhere but where a space is typed or presses', async () => {
    renderApp(`/works/${IDS.song}/text`)
    fireEvent.click(await screen.findByRole('button', { name: play('mix.wav') }))
    const player = await bar()

    fireEvent.keyDown(document.body, { code: 'Space', key: ' ' })
    expect(paused).toBe(true)
    fireEvent.keyDown(within(player).getByRole('link'), { code: 'Space', key: ' ' })
    expect(paused).toBe(false)
    fireEvent.keyDown(within(player).getByRole('button', { name: en.player.close }), {
      code: 'Space',
      key: ' ',
    })
    const field = document.body.appendChild(document.createElement('input'))
    fireEvent.keyDown(field, { code: 'Space', key: ' ' })
    field.remove()
    expect(paused).toBe(false)
  })

  it('brings a sound back from the cloud before it plays it', async () => {
    files = []
    marks = [away('far.wav')]
    const { client } = renderApp(`/works/${IDS.song}/text`)
    fireEvent.click(await screen.findByRole('button', { name: play('far.wav') }))
    expect(await within(await bar()).findByText(en.player.waiting)).toBeVisible()
    await waitFor(() =>
      expect(backend.argsOf('cloud_fetch')).toEqual([
        { paths: [`${FOLDER}/far.wav`], language: 'en' },
      ]),
    )
    await settled(client)
    expect(paused).toBe(true)
    expect(within(await bar()).getByText(en.player.waiting)).toBeVisible()

    files = [sound('far.wav')]
    marks = [{ ...away('far.wav'), standing: 'up' }]
    await client.invalidateQueries({ queryKey: ['assets'] })
    await waitFor(() => expect(paused).toBe(false))
    expect(within(await bar()).queryByText(en.player.waiting)).toBeNull()
  })

  it('puts itself away when the cloud would not give the file', async () => {
    files = []
    marks = [away('far.wav')]
    backend.answer('cloud_fetch', () => ({ count: 0, bytes: 0, skipped: ['far.wav'] }))
    renderApp(`/works/${IDS.song}/text`)
    fireEvent.click(await screen.findByRole('button', { name: play('far.wav') }))
    expect(await screen.findByText(say(en.player.notBack, { name: 'far.wav' }))).toBeVisible()
    expect(noBar()).toBeNull()
  })

  it('shows a clip over the screen, folds it into the bar and brings it back', async () => {
    files = [sound('take.mp4')]
    const { client } = renderApp(`/works/${IDS.song}/text`)
    await settled(client)
    act(() =>
      playTrack({
        path: `${FOLDER}/take.mp4`,
        name: 'take.mp4',
        where: '',
        clip: true,
        about: { title: 'Harbour lights', to: `/works/${IDS.song}` },
      }),
    )
    const clip = await screen.findByRole('region', { name: en.clip.title })
    fireEvent.keyDown(within(clip).getByRole('button', { name: en.clip.move }), {
      key: 'ArrowLeft',
    })
    const kept = JSON.parse(localStorage.getItem('kilna.clipWindow')!) as { x: number }
    fireEvent.keyDown(within(clip).getByRole('button', { name: en.clip.move }), {
      key: 'ArrowLeft',
    })
    expect(JSON.parse(localStorage.getItem('kilna.clipWindow')!)).toMatchObject({
      x: kept.x - 24,
    })

    fireEvent.click(within(clip).getByRole('button', { name: en.clip.fold }))
    expect(screen.queryByRole('region', { name: en.clip.title })).toBeNull()
    expect(paused).toBe(false)
    fireEvent.click(within(await bar()).getByRole('button', { name: en.clip.show }))
    expect(screen.getByRole('region', { name: en.clip.title })).toBeVisible()
  })

  it('draws no window for a sound', async () => {
    renderApp(`/works/${IDS.song}/text`)
    fireEvent.click(await screen.findByRole('button', { name: play('mix.wav') }))
    await bar()
    expect(screen.queryByRole('region', { name: en.clip.title })).toBeNull()
  })
})
