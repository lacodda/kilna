import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Mixtape, WorkFile } from '@/lib/api/types'
import { openTool } from '@/lib/dock'
import { readPlaying } from '@/lib/player'
import { readQueue, replaceQueue, setRepeat } from '@/lib/queue'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The player's queue (v1.34, ADR 0189): works heard one after another, put
 * there from wherever they stand, and kept as a mixtape.
 */

const sound = (name: string, modified = NOW): WorkFile => ({
  key: name,
  path: `D:/media/${name}`,
  name,
  lies: 'folder',
  relative: name,
  size: 1024,
  modified,
  missing: false,
  roles: [],
  also: [],
})

const world = studio()
const titleOf = (id: string) => world.works.find((work) => work.id === id)!.title
const SONG = { workId: IDS.song, title: titleOf(IDS.song) }
const VIDEO = { workId: IDS.video, title: titleOf(IDS.video) }

let backend: Backend
let files: Record<string, WorkFile[]>
let mixtapes: Mixtape[]

const say = (text: string, values: Record<string, string>) =>
  Object.entries(values).reduce((said, [key, value]) => said.replace(`{{${key}}}`, value), text)
const heard = () => readPlaying().track?.name
const end = () =>
  act(() => void document.querySelector('video[data-player]')!.dispatchEvent(new Event('ended')))
const queue = () => screen.findByRole('complementary', { name: en.listen.title })

beforeEach(() => {
  files = {
    [IDS.song]: [
      sound('old.wav', '2026-01-01T00:00:00Z'),
      sound('new.wav', '2026-02-01T00:00:00Z'),
    ],
    [IDS.video]: [sound('clip.wav')],
  }
  mixtapes = []
  let paused = true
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
    ...answersFor(world),
    work_files: ({ workId }) => ({
      folder: { state: 'noRoot', files: [], truncated: false, file: { state: 'noFolder' } },
      files: files[workId as string] ?? [],
      truncated: false,
    }),
    work_cloud: () => ({ on: false, marks: [] }),
    list_mixtapes: () => mixtapes,
    create_mixtape: ({ mixtape }) => ({ id: 'm', ...(mixtape as object) }),
  })
})
afterEach(() => vi.restoreAllMocks())

describe('the queue', () => {
  it('goes from work to work, and ends with the last', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    act(() => replaceQueue([{ ...SONG, file: 'old.wav' }, VIDEO]))
    await waitFor(() => expect(heard()).toBe('old.wav'))
    end()
    await waitFor(() => expect(heard()).toBe('clip.wav'))
    end()
    await settled(client)
    expect(heard()).toBe('clip.wav')
    expect(readPlaying().playing).toBe(false)

    act(() => setRepeat('all'))
    end()
    await waitFor(() => expect(heard()).toBe('old.wav'))
  })

  it('takes the newest sound where the chosen one is gone, and passes a silent work by', async () => {
    files[IDS.video] = []
    renderApp('/calendar')
    await screen.findByRole('link', { name: new RegExp(`^${en.nav.calendar}`) })
    act(() => replaceQueue([VIDEO, { ...SONG, file: 'gone.wav' }]))
    await waitFor(() => expect(heard()).toBe('new.wav'))
    expect(screen.getByText(say(en.listen.silent, { title: VIDEO.title }))).toBeVisible()
  })

  it('plays the finished file first, and a clip where a work has no sound', async () => {
    files[IDS.song]![0]!.roles = ['finished']
    files[IDS.video] = [sound('take.mp4')]
    const { client } = renderApp('/calendar')
    await settled(client)
    act(() => replaceQueue([SONG, VIDEO]))
    await waitFor(() => expect(heard()).toBe('old.wav'))
    end()
    await waitFor(() => expect(heard()).toBe('take.mp4'))
    expect(screen.getByRole('region', { name: en.clip.title })).toBeVisible()
  })

  it('does not go round for ever when nothing in it has a sound', async () => {
    files = {}
    const { client } = renderApp('/calendar')
    await screen.findByRole('link', { name: new RegExp(`^${en.nav.calendar}`) })
    act(() => {
      setRepeat('all')
      replaceQueue([SONG, VIDEO])
    })
    await settled(client)
    await waitFor(() => expect(backend.argsOf('work_files')).toHaveLength(2))
    await settled(client)
    expect(backend.argsOf('work_files')).toHaveLength(2)
    expect(heard()).toBeUndefined()
  })

  it('is filled from a card, and kept as a mixtape', async () => {
    renderApp(`/works/${IDS.song}/text`)
    const head = (await screen.findByRole('heading', { name: SONG.title })).closest('header')!
    const choose = async (name: string) => {
      fireEvent.click(within(head).getByRole('button', { name: SONG.title }))
      fireEvent.click(await screen.findByRole('menuitem', { name }))
    }
    // Next after silence is now.
    await choose(en.listen.next)
    await waitFor(() => expect(heard()).toBe('new.wav'))
    await choose(en.listen.later)
    await waitFor(() => expect(readQueue().items).toHaveLength(2))

    act(() => openTool('queue'))
    const tool = await queue()
    expect(within(tool).getAllByRole('listitem')).toHaveLength(2)
    fireEvent.click(within(tool).getByRole('button', { name: en.listen.keep }))
    fireEvent.change(await screen.findByRole('textbox', { name: en.listen.name }), {
      target: { value: 'Evening walk' },
    })
    fireEvent.click(screen.getByRole('button', { name: en.listen.keepConfirm }))
    await waitFor(() =>
      expect(backend.argsOf('create_mixtape')).toEqual([
        {
          mixtape: {
            name: 'Evening walk',
            items: [{ work_id: IDS.song }, { work_id: IDS.song }],
          },
        },
      ]),
    )
  })

  it('plays a mixtape in place of the queue, without the works that are gone', async () => {
    mixtapes = [
      {
        id: 'm',
        profile_id: IDS.profile,
        name: 'Evening walk',
        items: [{ work_id: 'binned' }, { work_id: IDS.video }, { work_id: IDS.song }],
        created_at: NOW,
        updated_at: NOW,
      },
    ]
    renderApp('/calendar')
    await screen.findByRole('link', { name: new RegExp(`^${en.nav.calendar}`) })
    act(() => openTool('queue'))
    const tool = await queue()
    fireEvent.click(
      await within(tool).findByRole('button', {
        name: say(en.player.play, { name: 'Evening walk' }),
      }),
    )
    await waitFor(() => expect(heard()).toBe('clip.wav'))
    expect(readQueue().items.map((one) => one.workId)).toEqual([IDS.video, IDS.song])
  })
})
