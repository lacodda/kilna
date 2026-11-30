import { beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { open } from '@tauri-apps/plugin-dialog'
import type { Asset } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The Files tab: a grid of tiles, the cover tagged, and a removal that asks
 * first - the one removal in the card nothing brings back. On the clip: a
 * song has no Files tab since v0.86, going out only as what is made from it.
 */

const COVER: Asset = {
  trial_id: null,
  id: 'a-cover',
  profile_id: IDS.profile,
  work_id: IDS.video,
  release_id: null,
  kind: 'cover',
  path: 'C:/ws/media/a-cover.png',
  label: null,
  original_name: 'lanterns-cover.png',
  style_brick_id: null,
  note_id: null,
  canon_fact_id: null,
  created_at: NOW,
  size_bytes: 1024,
  modified_at: NOW,
}

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))

/** What the window hears of files held over it and dropped on it - by the
 *  one listener dowel's `windowDrop` puts up for every zone. */
type Dropped = (event: {
  payload: { type: string; paths: string[]; position: { x: number; y: number } }
}) => void
const AT = { x: 0, y: 0 }
let drop: Dropped = () => {}
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: (heard: Dropped) => {
      drop = heard
      return Promise.resolve(() => {})
    },
  }),
}))

let backend: Backend
/** What stands attached to the clip. */
let attached: Asset[]

beforeEach(() => {
  localStorage.clear()
  vi.mocked(open).mockReset()
  attached = [COVER]
  backend = mockBackend({
    ...answersFor(studio()),
    list_work_assets: ({ workId }) => (workId === IDS.video ? attached : []),
    detach_asset: () => null,
    rename_asset: ({ id, label }) => {
      attached = attached.map((one) =>
        one.id === id ? { ...one, label: (label as string | null) ?? null } : one,
      )
      return attached.find((one) => one.id === id)!
    },
    move_asset_to_folder: ({ id }) => {
      attached = attached.map((one) =>
        one.id === id ? { ...one, path: 'D:/Media/clips/lanterns/images/lanterns-cover.png' } : one,
      )
      return attached.find((one) => one.id === id)!
    },
    attach_asset: ({ source }) => {
      const name = String(source).split('/').pop()!
      const asset: Asset = {
        ...COVER,
        id: `a-${name}`,
        kind: 'attachment',
        path: `C:/ws/media/a-${name}`,
        original_name: name,
        size_bytes: 2048,
      }
      attached = [...attached, asset]
      return asset
    },
  })
})

describe('a file on the card', () => {
  it('is tagged as the cover when it is one', async () => {
    renderApp(`/works/${IDS.video}/files`)
    const tile = (await screen.findByText('lanterns-cover.png')).closest('li')!
    expect(within(tile).getByText(en.files.cover)).toBeVisible()
  })

  it('is removed only once the question is answered', async () => {
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.files.detach }))
    const question = await screen.findByRole('alertdialog')
    expect(
      within(question).getByText(en.files.detachTitle.replace('{{name}}', 'lanterns-cover.png')),
    ).toBeVisible()
    expect(backend.argsOf('detach_asset')).toEqual([])

    fireEvent.click(within(question).getByRole('button', { name: en.files.detachConfirm }))
    await waitFor(() => expect(backend.argsOf('detach_asset')).toEqual([{ id: COVER.id }]))
  })

  it('can be any file, and several are attached at once (FR-14)', async () => {
    vi.mocked(open).mockResolvedValue(['D:/in/lyrics.txt', 'D:/in/subs.srt', 'D:/in/stems.zip'])
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.files.attach }))
    await waitFor(() => expect(backend.argsOf('attach_asset')).toHaveLength(3))

    // Asked for with no filter and for as many as are picked - the cover is
    // the one thing that has to be a picture.
    expect(vi.mocked(open).mock.calls[0]![0]).toEqual({ multiple: true })
    expect(backend.argsOf('attach_asset').map((call) => call.source)).toEqual([
      'D:/in/lyrics.txt',
      'D:/in/subs.srt',
      'D:/in/stems.zip',
    ])
    // One word for the lot.
    expect(
      await screen.findByText(en.files.attachedMany_other.replace('{{count}}', '3')),
    ).toBeVisible()
    // Filed by what they are: none of the three is a picture.
    const other = (await screen.findByRole('heading', { name: /^Other · 3$/ })).closest('section')!
    expect(within(other).getByText('subs.srt')).toBeVisible()

    fireEvent.click(screen.getByRole('button', { name: en.files.changeCover }))
    await waitFor(() => expect(vi.mocked(open)).toHaveBeenCalledTimes(2))
    expect(vi.mocked(open).mock.calls[1]![0]).toMatchObject({ multiple: false })
    expect(vi.mocked(open).mock.calls[1]![0]).toHaveProperty('filters')
  })

  it('is dropped onto a place drawn for it when nothing is attached yet', async () => {
    attached = []
    const { client } = renderApp(`/works/${IDS.video}/files`)
    expect(await screen.findByText(en.files.dropZone)).toBeVisible()
    await settled(client)

    // Held over the window, the place says so.
    act(() => drop({ payload: { type: 'over', paths: [], position: AT } }))
    expect(screen.getAllByText(en.files.dropHere).length).toBeGreaterThan(0)

    act(() =>
      drop({
        payload: { type: 'drop', paths: ['D:/in/take.mov', 'D:/in/mix.flac'], position: AT },
      }),
    )
    await waitFor(() => expect(backend.argsOf('attach_asset')).toHaveLength(2))
    expect(
      await screen.findByText(en.files.attachedMany_other.replace('{{count}}', '2')),
    ).toBeVisible()
    expect(await screen.findByText('take.mov')).toBeVisible()
    expect(screen.queryByText(en.files.dropZone)).toBeNull()
  })

  it('is called something else on screen, and keeps its own file (FR-14)', async () => {
    const { client } = renderApp(`/works/${IDS.video}/files`)
    const tile = () => screen.getByText(/lanterns-cover\.png|Lanterns, final/).closest('li')!
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    fireEvent.contextMenu(tile())
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.rename }))
    const asking = await screen.findByRole('dialog', {
      name: en.files.menu.renameTitle.replace('{{name}}', 'lanterns-cover.png'),
    })
    const name = within(asking).getByRole('textbox', {
      name: en.files.menu.renameLabelAttached,
    })
    expect(name).toHaveValue('lanterns-cover.png')
    fireEvent.change(name, { target: { value: 'Lanterns, final' } })
    fireEvent.click(within(asking).getByRole('button', { name: en.files.menu.renameConfirm }))

    await waitFor(() =>
      expect(backend.argsOf('rename_asset')).toEqual([{ id: COVER.id, label: 'Lanterns, final' }]),
    )
    expect(await screen.findByText('Lanterns, final')).toBeVisible()
    // Typed back to the name it came with, it has no name of its own again.
    await settled(client)
    fireEvent.contextMenu(tile())
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.rename }))
    const again = await screen.findByRole('dialog', {
      name: en.files.menu.renameTitle.replace('{{name}}', 'Lanterns, final'),
    })
    fireEvent.change(within(again).getByRole('textbox'), {
      target: { value: 'lanterns-cover.png' },
    })
    fireEvent.click(within(again).getByRole('button', { name: en.files.menu.renameConfirm }))
    await waitFor(() => expect(backend.argsOf('rename_asset')).toHaveLength(2))
    expect(backend.argsOf('rename_asset')[1]).toEqual({ id: COVER.id, label: null })
  })

  it("moves into the work's folder only when the work has one to move it to", async () => {
    const { client, unmount } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)
    // No media folder on this machine: nowhere to move it.
    fireEvent.contextMenu(screen.getByText('lanterns-cover.png').closest('li')!)
    await screen.findByRole('menuitem', { name: en.files.menu.rename })
    expect(screen.queryByRole('menuitem', { name: en.files.menu.toFolder })).toBeNull()
    unmount()

    backend.answer('work_folder', () => ({
      state: 'absent',
      root: 'D:/Media',
      path: 'D:/Media/clips/lanterns',
      template: 'clips/{title}',
      files: [],
      truncated: false,
      file: { state: 'noFolder' },
    }))
    const again = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(again.client)
    fireEvent.contextMenu(screen.getByText('lanterns-cover.png').closest('li')!)
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.toFolder }))
    await waitFor(() => expect(backend.argsOf('move_asset_to_folder')).toEqual([{ id: COVER.id }]))
  })

  it('stands in one table, its groups as rows, sorted by a heading (v0.172)', async () => {
    localStorage.setItem('kilna.files.look', JSON.stringify({ view: 'table' }))
    attached = [
      COVER,
      { ...COVER, id: 'a-big', kind: 'attachment', original_name: 'big.txt', size_bytes: 9000 },
      { ...COVER, id: 'a-small', kind: 'attachment', original_name: 'small.txt', size_bytes: 10 },
    ]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('big.txt')
    await settled(client)

    // One table for every group.
    expect(screen.getAllByRole('table')).toHaveLength(1)
    const order = () =>
      screen
        .getAllByRole('row')
        .map((row) => row.textContent ?? '')
        .filter((text) => text.includes('.txt'))
        .map((text) => (text.includes('big') ? 'big' : 'small'))
    expect(order()).toEqual(['big', 'small'])

    fireEvent.click(screen.getByRole('button', { name: en.files.column.size }))
    await waitFor(() => expect(order()).toEqual(['small', 'big']))
    fireEvent.click(screen.getByRole('button', { name: en.files.column.size }))
    await waitFor(() => expect(order()).toEqual(['big', 'small']))
    expect(JSON.parse(localStorage.getItem('kilna.files.look')!)).toMatchObject({
      sort: 'size',
      descending: true,
    })
  })
})
