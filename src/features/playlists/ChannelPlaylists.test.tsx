import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { ChannelApart, PlaylistSettled, Plugin } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, listed, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The playlists against the channel's (v0.253, ADR 0148): read when asked,
 * each difference ticked apart, and settled one way or the other - for one
 * playlist, or for all of them.
 */

const DEMO = {
  executable: 'kilna-plugin-demo',
  usable: true,
  enabled: true,
  manifest: {
    key: 'demo',
    name: 'Demo',
    version: '1.0.0',
    commands: [],
    publish: { service: 'Demo', offers: ['check', 'playlists', 'set_playlists'] },
  },
} as unknown as Plugin

const CHANNEL = `/playlists/channel:${DEMO.executable}`

let backend: Backend
let workspace: Studio

function apart(): ChannelApart {
  const item = (id: string) =>
    listed(
      workspace.works,
      workspace.releases.find((row) => row.id === id)!,
    )
  return {
    plugin: DEMO.executable,
    read_at: '2026-12-20T10:00:00Z',
    same: 3,
    prices: { make: 50, change: 50, add: 50, remove: 50, move: 50 },
    apart: [
      {
        playlist_id: IDS.playlist,
        title: 'Night Roads',
        page: { id: 'PLn', url: 'https://video.example/list/PLn', title: 'Roads' },
        words: {
          title_here: 'Night Roads',
          title_there: 'Roads',
          text_here: 'After dark.',
          text_there: '',
        },
        here: [item(IDS.youtube)],
        there: [item(IDS.audioRelease)],
        moves: 2,
        unknown: 4,
        waiting: 1,
      },
      {
        title: 'First Light',
        page: { id: 'PLf', url: 'https://video.example/list/PLf', title: 'First Light' },
        here: [],
        there: [item(IDS.youtube)],
        moves: 0,
        unknown: 0,
        waiting: 0,
      },
    ],
  }
}

beforeEach(() => {
  workspace = studio()
  for (const kind of workspace.profile.config.work_kinds) {
    for (const door of kind.release_kinds ?? []) door.publisher = DEMO.executable
  }
  backend = mockBackend({
    ...answersFor(workspace),
    list_plugins: () => [DEMO],
    list_channel_playlists: () => [apart()],
    take_channel_playlists: ({ asked }) => (asked as PlaylistSettled[]).length,
    set_channel_playlists: () => ({ playlists: 1, left: [], message: 'Brought up to date: 1.' }),
  })
})

async function opened(path: string) {
  const { client } = renderApp(path)
  const main = await screen.findByRole('main')
  await settled(client)
  return { client, main }
}

const all = { words: true, here: true, there: true, order: true }
const night: PlaylistSettled = { playlist_id: IDS.playlist, page: 'PLn', ...all }

describe('the playlists against the channel', () => {
  it('are read when asked, and not before', async () => {
    let read: ChannelApart[] = []
    backend.answer('list_channel_playlists', () => read)
    backend.answer('read_channel_playlists', () => {
      read = [apart()]
      return { playlists: 5, left: [{ title: 'Old Days', why: 'It is private' }] }
    })
    const { client, main } = await opened(CHANNEL)
    expect(backend.argsOf('read_channel_playlists')).toEqual([])

    fireEvent.click(within(main).getByRole('button', { name: en.playlists.channel.read }))
    await settled(client)
    const card = await within(main).findByRole('listitem', { name: 'Night Roads' })
    expect(card).toHaveTextContent('4 videos on Demo are no releases of this space')
    expect(main).toHaveTextContent('It is private')
    expect(main).toHaveTextContent('3 are the same')
  })

  it('say what each way does, for what is left ticked', async () => {
    const { client, main } = await opened(CHANNEL)
    const card = within(main).getByRole('listitem', { name: 'Night Roads' })
    expect(card).toHaveTextContent(
      'the name and the text · puts in 1 · takes out 1 · moves 2 · costs 250',
    )
    expect(card).toHaveTextContent(
      'the name and the text · puts in 1 · takes out 1 · the order from there',
    )

    fireEvent.click(within(card).getByRole('checkbox', { name: /only on Demo/ }))
    fireEvent.click(within(card).getByRole('checkbox', { name: en.playlists.channel.part.words }))
    expect(card).toHaveTextContent('puts in 1 · moves 2 · costs 150')
    fireEvent.click(within(card).getByRole('button', { name: 'To Demo' }))
    await settled(client)
    expect(backend.argsOf('set_channel_playlists')).toMatchObject([
      { executable: DEMO.executable, asked: [{ ...night, words: false, there: false }] },
    ])
    expect(main).toHaveTextContent('Brought up to date: 1.')
  })

  it('say what the allowance left undone, to be asked for again', async () => {
    backend.answer('set_channel_playlists', () => ({
      playlists: 0,
      stop: 'quota',
      left: [{ title: 'Night Roads', why: 'The day is spent' }],
    }))
    const { client, main } = await opened(CHANNEL)
    const card = within(main).getByRole('listitem', { name: 'Night Roads' })
    fireEvent.click(within(card).getByRole('button', { name: 'To Demo' }))
    await settled(client)
    const said = within(main).getByRole('status')
    expect(said).toHaveTextContent('Demo takes no more changes today.')
    expect(said).toHaveTextContent('1 not done')
    expect(within(main).getByRole('listitem', { name: 'Night Roads' })).toBeVisible()
  })

  it('are taken from the channel as one edit, one only it has among them', async () => {
    const { client, main } = await opened(CHANNEL)
    const only = within(main).getByRole('listitem', { name: 'First Light' })
    // The channel is not told of a playlist only it has.
    expect(within(only).queryByRole('button', { name: 'To Demo' })).toBeNull()
    expect(only).toHaveTextContent('adds it here with 1 release')

    fireEvent.click(within(main).getByRole('button', { name: 'Take 2 from Demo' }))
    await settled(client)
    expect(backend.argsOf('take_channel_playlists')).toEqual([
      { executable: DEMO.executable, asked: [night, { page: 'PLf', ...all }] },
    ])
  })

  it('are brought to the channel all at once only when a person says so', async () => {
    const { client, main } = await opened(CHANNEL)
    fireEvent.click(within(main).getByRole('button', { name: 'Bring 1 to Demo' }))
    const sure = await screen.findByRole('alertdialog')
    expect(sure).toHaveTextContent('Puts in 1 video. Takes out 1 video. Moves 2 videos.')
    expect(backend.argsOf('set_channel_playlists')).toEqual([])
    fireEvent.click(within(sure).getByRole('button', { name: 'Change on Demo' }))
    await settled(client)
    expect(backend.argsOf('set_channel_playlists')).toMatchObject([{ asked: [night] }])
  })

  it('go back on the channel to how they stood before the change', async () => {
    const before = [{ playlist: IDS.playlist, title: 'Roads', url: 'u', order: true }]
    backend.answer('set_channel_playlists', () => ({ playlists: 1, left: [], before }))
    backend.answer('restore_channel_playlists', () => ({ playlists: 1, left: [], before: [] }))
    const { client, main } = await opened(CHANNEL)
    expect(within(main).queryByRole('button', { name: en.undo.putBack })).toBeNull()

    const card = within(main).getByRole('listitem', { name: 'Night Roads' })
    fireEvent.click(within(card).getByRole('button', { name: 'To Demo' }))
    fireEvent.click(await within(main).findByRole('button', { name: en.undo.putBack }))
    await settled(client)
    expect(backend.argsOf('restore_channel_playlists')).toMatchObject([
      { executable: DEMO.executable, before },
    ])
    expect(within(main).queryByRole('button', { name: en.undo.putBack })).toBeNull()
  })

  it('are asked about before one is made there', async () => {
    const made = apart()
    delete made.apart[0]!.page
    delete made.apart[0]!.words
    backend.answer('list_channel_playlists', () => [made])
    const { client, main } = await opened(CHANNEL)
    const card = within(main).getByRole('listitem', { name: 'Night Roads' })
    fireEvent.click(within(card).getByRole('button', { name: 'To Demo' }))
    const sure = await screen.findByRole('alertdialog')
    expect(sure).toHaveTextContent('deleted only on Demo')
    expect(backend.argsOf('set_channel_playlists')).toEqual([])
    fireEvent.click(within(sure).getByRole('button', { name: 'Change on Demo' }))
    await settled(client)
    expect(backend.argsOf('set_channel_playlists')).toHaveLength(1)
  })

  it('are said on an open playlist and on the first screen, with the way there', async () => {
    const { client, main } = await opened(`/playlists/${IDS.playlist}`)
    expect(main).toHaveTextContent('Stands otherwise on Demo.')
    fireEvent.click(within(main).getByRole('button', { name: en.playlists.channel.compare }))
    await settled(client)
    expect(await within(main).findByRole('list', { name: en.playlists.channel.list })).toBeVisible()
  })

  it('have no place in a space whose plugin does not read them', async () => {
    const plain = {
      ...DEMO,
      manifest: { ...DEMO.manifest, publish: { service: 'Demo', offers: ['check'] } },
    }
    backend.answer('list_plugins', () => [plain])
    const { main } = await opened('/playlists')
    await waitFor(() => expect(within(main).getByText('Night Roads')).toBeInTheDocument())
    expect(within(main).queryByRole('button', { name: /On Demo/ })).toBeNull()
  })
})
