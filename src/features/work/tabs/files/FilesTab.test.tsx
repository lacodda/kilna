import { beforeEach, describe, expect, it, onTestFinished, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { open } from '@tauri-apps/plugin-dialog'
import type {
  Asset,
  CloudMark,
  CloudSend,
  CloudStanding,
  WorkFile,
  WorkFiles,
  WorkFolder,
} from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { dragOut } from '@/lib/dragOut'

/*
 * The Files tab, as one list (v0.189): what lies in the work's folder on
 * disk and what kilna records against it, drawn together, each marked with
 * what it is to the work. Until v0.189 the attached files stood in a list of
 * their own above the folder's, and a file attached in place stood in the
 * first only.
 */

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))
// A frame is drawn by the window's own video; jsdom has none to draw.
vi.mock('@/lib/videoFrame', () => ({
  frameOf: vi.fn(() =>
    Promise.resolve({ bytes: new Uint8Array([9, 9]), name: 'take-2-frame-0-12.jpg' }),
  ),
}))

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

const ROOT = 'D:\\media'
const FOLDER = `${ROOT}\\songs\\Harbour lights`

const RECORD: Asset = {
  trial_id: null,
  id: 'a-cover',
  profile_id: IDS.profile,
  work_id: IDS.video,
  release_id: null,
  kind: 'cover',
  path: 'C:/ws/media/a-cover',
  label: null,
  original_name: 'lanterns-cover.png',
  style_brick_id: null,
  note_id: null,
  canon_fact_id: null,
  created_at: NOW,
  size_bytes: 1024,
  modified_at: NOW,
}

/** A file in the work's folder, as the backend lists it. */
function onDisk(relative: string, extra: Partial<WorkFile> = {}): WorkFile {
  const path = `${FOLDER}\\${relative.replaceAll('/', '\\')}`
  return {
    key: path,
    path,
    name: relative.split('/').pop()!,
    lies: 'folder',
    relative,
    size: 1024,
    modified: NOW,
    missing: false,
    roles: [],
    also: [],
    ...extra,
  }
}

/** A copy the space keeps in its own `media/`, read by the name it was
 *  given or arrived under. */
function kept(asset: Asset, extra: Partial<WorkFile> = {}): WorkFile {
  return {
    key: asset.id,
    path: asset.path,
    name: asset.label ?? asset.original_name ?? asset.id,
    lies: 'media',
    size: asset.size_bytes,
    modified: asset.modified_at,
    missing: false,
    asset,
    roles: asset.kind === 'cover' ? ['cover'] : [],
    also: [],
    ...extra,
  }
}

const NO_ROOT: WorkFolder = {
  state: 'noRoot',
  files: [],
  truncated: false,
  file: { state: 'noFolder' },
}

const FOUND: WorkFolder = {
  state: 'found',
  root: ROOT,
  path: FOLDER,
  template: 'songs/{origin.title}',
  files: [],
  truncated: false,
  file: { state: 'noFolder' },
}

const SONG_FILES = (): WorkFile[] => [
  onDisk('audio-release/v1/mix-final.wav', { modified: '2026-09-20T10:00:00Z' }),
  onDisk('audio-release/v1/mix-rough.wav', { modified: '2026-09-10T10:00:00Z' }),
  onDisk('clip/v1/take-2.mp4'),
  onDisk('notes.md'),
  onDisk('still.png'),
]

let backend: Backend
let folder: WorkFolder
let files: WorkFile[]

/** The backend's answer for the list: the folder as it is read, its files. */
const listed = (): WorkFiles => ({ folder, files, truncated: false })

function answers() {
  return {
    ...answersFor(studio()),
    work_files: listed,
    work_folder: () => folder,
    detach_asset: () => null,
    open_media: () => null,
    open_work_folder: () => {
      folder = { ...FOUND }
      files = []
      return folder
    },
    read_text_file: () => ({ text: 'First line of the notes.', truncated: false, size: 24 }),
    read_media_facts: () => ({
      duration_ms: 125_400,
      video: 'H.264',
      audio: 'AAC',
      width: 1920,
      height: 1080,
      sample_rate: 48_000,
      channels: 2,
      bits: null,
    }),
    rename_asset: ({ id, label }: Record<string, unknown>) => {
      files = files.map((one) =>
        one.asset !== undefined && one.asset.id === id
          ? kept({ ...one.asset, label: (label as string | null) ?? null })
          : one,
      )
      return files.find((one) => one.asset?.id === id)!.asset!
    },
    rename_work_file: ({ name }: Record<string, unknown>) => name,
    trash_folder_file: () => folder,
    move_asset_to_folder: ({ id }: Record<string, unknown>) =>
      files.find((one) => one.asset?.id === id)!.asset!,
    paste_asset: ({ name }: Record<string, unknown>) => {
      const asset: Asset = {
        ...RECORD,
        id: `a-${String(name)}`,
        kind: 'attachment',
        path: `C:/ws/media/a-${String(name)}`,
        original_name: String(name),
        size_bytes: 3,
      }
      files = [...files, kept(asset)]
      return asset
    },
    attach_asset: ({ source }: Record<string, unknown>) => {
      const name = String(source).split('/').pop()!
      const asset: Asset = {
        ...RECORD,
        id: `a-${name}`,
        kind: 'attachment',
        path: `C:/ws/media/a-${name}`,
        original_name: name,
        size_bytes: 2048,
      }
      files = [...files, kept(asset)]
      return asset
    },
    choose_cover: ({ id }: Record<string, unknown>) =>
      files.find((one) => one.asset?.id === id)!.asset!,
    choose_cover_file: () => RECORD,
    relink_asset: ({ id }: Record<string, unknown>) =>
      files.find((one) => one.asset?.id === id)!.asset!,
    found_again: () => [
      {
        path: `${FOLDER}\\images\\lanterns-cover (2).png`,
        relative: 'images/lanterns-cover (2).png',
        size: 1024,
        modified: NOW,
      },
    ],
    update_work: ({ id }: Record<string, unknown>) => studio().works.find((one) => one.id === id)!,
    last_undoable: () => ({ undoable: null, stoppedBy: null }),
  }
}

beforeEach(() => {
  // The look is the person's, kept on this machine: each test starts from
  // the default one.
  localStorage.clear()
  vi.mocked(open).mockReset()
  folder = NO_ROOT
  files = [kept(RECORD)]
  backend = mockBackend(answers())
})

const headings = () =>
  screen.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)

const tileOf = (name: string) => screen.getByText(name).closest('li')!

describe("a work's files, as one list", () => {
  it('marks the cover on its tile', async () => {
    renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    expect(within(tileOf('lanterns-cover.png')).getByLabelText(en.files.role.cover)).toBeVisible()
  })

  it("draws the folder's files and the space's copies together, by type or by where each lies", async () => {
    folder = FOUND
    files = [kept(RECORD), ...SONG_FILES()]
    renderApp(`/works/${IDS.video}/files`)
    expect(await screen.findByText(FOLDER)).toBeVisible()
    // By what they are (FR-14): the cover kept in the space stands among the
    // folder's pictures, not in a list of its own.
    await waitFor(() =>
      expect(headings()).toEqual([
        `${en.files.category.image} · 2`,
        `${en.files.category.audio} · 2`,
        `${en.files.category.video} · 1`,
        `${en.files.category.other} · 1`,
      ]),
    )

    // Or by where they lie: the folder's own files first, then each folder
    // inside it, and the space's copies last.
    const bar = screen.getByRole('toolbar', { name: en.files.arrange })
    fireEvent.click(within(bar).getByRole('radio', { name: en.files.groupBy.place }))
    expect(headings()).toEqual([
      `${en.folder.top} · 2`,
      'audio-release/v1 · 2',
      'clip/v1 · 1',
      `${en.files.where.mediaGroup} · 1`,
    ])

    // As a table: where each lies, in words, beside its name.
    fireEvent.click(within(bar).getByRole('radio', { name: en.files.view.table }))
    const row = screen.getByText('lanterns-cover.png').closest('tr')!
    expect(within(row).getByText(en.files.where.media)).toBeVisible()
    const rough = screen.getByText('mix-rough.wav').closest('tr')!
    expect(within(rough).getByText('audio-release/v1')).toBeVisible()
  })

  it('draws a file with two names in the folder once, saying where else it lies', async () => {
    folder = FOUND
    files = [onDisk('cover.png', { also: ['images/cover.png'] })]
    renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('cover.png')
    // Its places one to a line, for the pointer; a reader hears them run on.
    const places = within(tileOf('cover.png')).getByLabelText(/^One file in 2 places/)
    expect(places).toHaveAttribute(
      'title',
      en.files.places_other
        .replace('{{count}}', '2')
        .replace('{{places}}', 'cover.png\nimages/cover.png'),
    )
    expect(screen.getAllByText('cover.png')).toHaveLength(1)
  })

  it('removes a copy of the space only once the question is answered', async () => {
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
    await waitFor(() => expect(backend.argsOf('detach_asset')).toEqual([{ id: RECORD.id }]))
  })

  it('takes any files, several at once (FR-14)', async () => {
    vi.mocked(open).mockResolvedValue(['D:/in/lyrics.txt', 'D:/in/subs.srt', 'D:/in/stems.zip'])
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.files.attach }))
    await waitFor(() => expect(backend.argsOf('attach_asset')).toHaveLength(3))
    // Asked for with no filter and for as many as are picked.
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
    expect(await screen.findByRole('heading', { name: /^Other · 3$/ })).toBeVisible()
  })

  it('is dropped onto a place drawn for it when the work has no files yet', async () => {
    files = []
    const { client } = renderApp(`/works/${IDS.video}/files`)
    expect(await screen.findByText(en.files.dropZone)).toBeVisible()
    await settled(client)

    act(() => drop({ payload: { type: 'over', paths: [], position: AT } }))
    expect(screen.getAllByText(en.files.dropHere).length).toBeGreaterThan(0)

    act(() =>
      drop({
        payload: { type: 'drop', paths: ['D:/in/take.mov', 'D:/in/mix.flac'], position: AT },
      }),
    )
    await waitFor(() => expect(backend.argsOf('attach_asset')).toHaveLength(2))
    expect(await screen.findByText('take.mov')).toBeVisible()
    expect(screen.queryByText(en.files.dropZone)).toBeNull()
  })

  it('names a copy of the space by a label, and keeps its own file (FR-14)', async () => {
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    fireEvent.contextMenu(tileOf('lanterns-cover.png'))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.rename }))
    const asking = await screen.findByRole('dialog', {
      name: en.files.menu.renameTitle.replace('{{name}}', 'lanterns-cover.png'),
    })
    const name = within(asking).getByRole('textbox', { name: en.files.menu.renameLabelAttached })
    fireEvent.change(name, { target: { value: 'Lanterns, final' } })
    fireEvent.click(within(asking).getByRole('button', { name: en.files.menu.renameConfirm }))
    await waitFor(() =>
      expect(backend.argsOf('rename_asset')).toEqual([{ id: RECORD.id, label: 'Lanterns, final' }]),
    )
    expect(await screen.findByText('Lanterns, final')).toBeVisible()
    expect(backend.argsOf('rename_work_file')).toEqual([])
  })

  it('renames a file of the folder on disk, and sends one to the recycle bin once asked', async () => {
    folder = FOUND
    files = SONG_FILES()
    const { client } = renderApp(`/works/${IDS.song}/files`)
    await screen.findByText('mix-rough.wav')
    await settled(client)

    fireEvent.contextMenu(tileOf('mix-rough.wav'))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.rename }))
    const asking = await screen.findByRole('dialog', {
      name: en.files.menu.renameTitle.replace('{{name}}', 'mix-rough.wav'),
    })
    const name = within(asking).getByRole('textbox', { name: en.files.menu.renameLabel })
    fireEvent.change(name, { target: { value: 'mix-v2.wav' } })
    fireEvent.click(within(asking).getByRole('button', { name: en.files.menu.renameConfirm }))
    await waitFor(() =>
      expect(backend.argsOf('rename_work_file')).toEqual([
        {
          workId: IDS.song,
          path: `${FOLDER}\\audio-release\\v1\\mix-rough.wav`,
          name: 'mix-v2.wav',
        },
      ]),
    )
    await settled(client)

    fireEvent.contextMenu(tileOf('mix-rough.wav'))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.toBin }))
    const question = await screen.findByRole('alertdialog')
    expect(within(question).getByText(en.files.menu.toBinBody)).toBeVisible()
    fireEvent.click(within(question).getByRole('button', { name: en.files.menu.toBinConfirm }))
    await waitFor(() =>
      expect(backend.argsOf('trash_folder_file')).toEqual([
        { workId: IDS.song, relative: 'audio-release/v1/mix-rough.wav' },
      ]),
    )
  })

  it("moves the space's copies into the work's folder only when it has one to name", async () => {
    const { client, unmount } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)
    // No media folder on this machine: nowhere to move it.
    fireEvent.contextMenu(tileOf('lanterns-cover.png'))
    await screen.findByRole('menuitem', { name: en.files.menu.rename })
    expect(screen.queryByRole('menuitem', { name: en.files.menu.toFolder })).toBeNull()
    unmount()

    folder = { ...FOUND, state: 'absent', path: 'D:/media/clips/lanterns' }
    const again = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(again.client)
    // The whole group at once, from its heading.
    const bar = screen.getByRole('toolbar', { name: en.files.arrange })
    fireEvent.click(within(bar).getByRole('radio', { name: en.files.groupBy.place }))
    fireEvent.click(screen.getByRole('button', { name: en.files.menu.toFolderAll }))
    await waitFor(() => expect(backend.argsOf('move_asset_to_folder')).toEqual([{ id: RECORD.id }]))
  })

  it('opens the next work of a kind as the last one was arranged, each kind its own (v0.196)', async () => {
    const view = (name: string) =>
      within(screen.getByRole('toolbar', { name: en.files.arrange })).getByRole('radio', { name })
    const open = async (workId: string) => {
      const shown = renderApp(`/works/${workId}/files`)
      await screen.findByText('lanterns-cover.png')
      await settled(shown.client)
      return shown
    }

    const song = await open(IDS.song)
    fireEvent.click(view(en.files.view.table))
    song.unmount()
    const video = await open(IDS.video)
    fireEvent.click(view(en.files.view.list))
    video.unmount()

    // The machine keeps the last look of all; the session, each kind's.
    await open(IDS.song)
    expect(view(en.files.view.table)).toHaveAttribute('aria-checked', 'true')
  })

  it('stands in one table, sorted by a heading (v0.172)', async () => {
    localStorage.setItem('kilna.files.look', JSON.stringify({ view: 'table' }))
    files = [
      kept(RECORD),
      kept({
        ...RECORD,
        id: 'a-big',
        kind: 'attachment',
        original_name: 'big.txt',
        size_bytes: 9000,
      }),
      kept({
        ...RECORD,
        id: 'a-small',
        kind: 'attachment',
        original_name: 'small.txt',
        size_bytes: 10,
      }),
    ]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('big.txt')
    await settled(client)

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
  })
})

describe("a work's cover", () => {
  it('is chosen among the work pictures first, and from the disk second', async () => {
    folder = FOUND
    files = [kept(RECORD), onDisk('still.png')]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('still.png')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.files.changeCover }))
    const picker = await screen.findByRole('dialog', { name: en.files.coverPicker.title })
    // The cover worn is not offered to itself.
    expect(
      within(picker).getByRole('button', {
        name: en.files.coverPicker.worn.replace('{{name}}', 'lanterns-cover.png'),
      }),
    ).toBeDisabled()
    // A picture of the folder nothing records is worn where it lies.
    fireEvent.click(
      within(picker).getByRole('button', {
        name: en.files.coverPicker.wear.replace('{{name}}', 'still.png'),
      }),
    )
    await waitFor(() =>
      expect(backend.argsOf('choose_cover_file')).toEqual([
        { workId: IDS.video, path: `${FOLDER}\\still.png` },
      ]),
    )
    expect(backend.argsOf('attach_asset')).toEqual([])

    fireEvent.click(screen.getByRole('button', { name: en.files.changeCover }))
    const again = await screen.findByRole('dialog', { name: en.files.coverPicker.title })
    vi.mocked(open).mockResolvedValue(null)
    fireEvent.click(within(again).getByRole('button', { name: en.files.coverPicker.fromDisk }))
    await waitFor(() => expect(vi.mocked(open)).toHaveBeenCalledTimes(1))
    expect(vi.mocked(open).mock.calls[0]![0]).toMatchObject({ multiple: false })
    expect(vi.mocked(open).mock.calls[0]![0]).toHaveProperty('filters')
  })

  it('is any picture with a record, worn from its menu', async () => {
    const candidate = { ...RECORD, id: 'a-alt', kind: 'candidate', original_name: 'alt.png' }
    files = [kept(RECORD), kept(candidate, { roles: ['candidate'] })]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('alt.png')
    await settled(client)

    fireEvent.contextMenu(tileOf('alt.png'))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.files.menu.setCover }))
    await waitFor(() => expect(backend.argsOf('choose_cover')).toEqual([{ id: 'a-alt' }]))
  })
})

describe('a file its record lost', () => {
  it('stands greyed where it was, and is found again among files of its name', async () => {
    folder = FOUND
    const gone = { ...RECORD, path: `${FOLDER}\\lanterns-cover.png` }
    files = [
      onDisk('lanterns-cover.png', {
        key: RECORD.id,
        asset: gone,
        missing: true,
        roles: ['cover'],
      }),
    ]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)
    expect(within(tileOf('lanterns-cover.png')).getByText(en.files.missing.tile)).toBeVisible()

    fireEvent.click(
      screen.getByRole('button', {
        name: en.files.missing.findNamed.replace('{{name}}', 'lanterns-cover.png'),
      }),
    )
    const finding = await screen.findByRole('dialog', {
      name: en.files.missing.findTitle.replace('{{name}}', 'lanterns-cover.png'),
    })
    expect(await within(finding).findByText('images/lanterns-cover (2).png')).toBeVisible()
    fireEvent.click(within(finding).getByRole('button', { name: en.files.missing.thisOne }))
    await waitFor(() =>
      expect(backend.argsOf('relink_asset')).toEqual([
        { id: RECORD.id, path: `${FOLDER}\\images\\lanterns-cover (2).png` },
      ]),
    )
    expect(backend.argsOf('found_again')[0]).toEqual({ workId: IDS.video, assetId: RECORD.id })
  })
})

describe("a work's folder on disk", () => {
  it('gives a song its files, and sets no cover', async () => {
    folder = FOUND
    files = SONG_FILES()
    renderApp(`/works/${IDS.song}/files`)
    expect(await screen.findByText(FOLDER)).toBeVisible()
    expect(await screen.findByText('notes.md')).toBeVisible()
    expect(screen.queryByRole('button', { name: en.files.setCover })).toBeNull()
    expect(screen.queryByRole('button', { name: en.files.changeCover })).toBeNull()
  })

  it('shows a file inside kilna, pages to the next, and opens its program only when asked', async () => {
    folder = FOUND
    files = SONG_FILES()
    const { client } = renderApp(`/works/${IDS.song}/files`)
    await screen.findByText('still.png')
    await settled(client)

    fireEvent.click(
      screen.getByRole('button', {
        name: en.picture.look.replace('{{name}}', 'still.png'),
      }),
    )
    const viewer = await screen.findByRole('dialog', { name: 'still.png' })
    expect(within(viewer).getByRole('img', { name: 'still.png' })).toBeVisible()
    expect(backend.argsOf('open_media')).toEqual([])

    // The next looked at - the sounds are heard, not looked at - is the
    // clip, and after it the text, read by the backend.
    fireEvent.click(within(viewer).getByRole('button', { name: en.viewer.next }))
    const clip = await screen.findByRole('dialog', { name: 'take-2.mp4' })
    // Under it, what its header says: its picture, how long, how encoded.
    expect(await within(clip).findByText(/1920×1080 · 2:05 · H\.264 · AAC/)).toBeVisible()
    expect(backend.argsOf('read_media_facts')).toEqual([
      { path: `${FOLDER}\\clip\\v1\\take-2.mp4` },
    ])
    fireEvent.click(within(clip).getByRole('button', { name: en.viewer.next }))
    const text = await screen.findByRole('dialog', { name: 'notes.md' })
    expect(await within(text).findByText('First line of the notes.')).toBeVisible()

    fireEvent.click(within(text).getByRole('button', { name: en.viewer.openOutside }))
    await waitFor(() =>
      expect(backend.argsOf('open_media')).toEqual([{ path: `${FOLDER}\\notes.md` }]),
    )
  })

  it('says a folder is not there yet, and makes it by opening it', async () => {
    folder = { ...FOUND, state: 'absent' }
    files = []
    const { client } = renderApp(`/works/${IDS.song}/files`)
    expect(await screen.findByText(en.folder.absent)).toBeVisible()
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.folder.openFolder }))
    await waitFor(() => expect(backend.argsOf('open_work_folder')).toEqual([{ workId: IDS.song }]))
    await waitFor(() => expect(screen.queryByText(en.folder.absent)).toBeNull())
    expect(screen.getByText(en.files.dropZone)).toBeVisible()
  })

  it('sends a workspace with no media folder to choose one', async () => {
    files = []
    renderApp(`/works/${IDS.song}/files`)
    expect(await screen.findByText(en.folder.noRoot, { exact: false })).toBeVisible()
    expect(screen.getByRole('button', { name: en.folder.chooseRoot })).toBeVisible()
  })

  it('says which field a folder name waits for', async () => {
    folder = {
      state: 'unfilled',
      root: ROOT,
      template: 'songs/{code}',
      unfilled: 'code',
      files: [],
      truncated: false,
      file: { state: 'noFolder' },
    }
    files = []
    renderApp(`/works/${IDS.song}/files`)
    expect(
      await screen.findByText(
        en.folder.unfilled
          .replace('{{template}}', 'songs/{code}')
          .replace('{{placeholder}}', 'code'),
      ),
    ).toBeVisible()
  })
})

describe("the card's player", () => {
  it('plays the newest sound of the work, and a sound tile asks it to', async () => {
    folder = FOUND
    files = SONG_FILES()
    renderApp(`/works/${IDS.song}/files`)
    await screen.findByText('mix-rough.wav')

    const inHeader = async (name: string) =>
      (
        await screen.findAllByRole('button', { name: en.player.play.replace('{{name}}', name) })
      ).filter((button) => button.closest('header') !== null)
    expect(await inHeader('mix-final.wav')).toHaveLength(1)

    const tile = tileOf('mix-rough.wav')
    fireEvent.click(
      within(tile).getByRole('button', {
        name: en.player.play.replace('{{name}}', 'mix-rough.wav'),
      }),
    )
    await waitFor(async () => expect(await inHeader('mix-rough.wav')).toHaveLength(1))
    expect(backend.argsOf('open_media')).toEqual([])
  })

  it('stays away from a work with nothing to play', async () => {
    folder = FOUND
    files = [onDisk('still.png')]
    renderApp(`/works/${IDS.song}/files`)
    await screen.findByText('still.png')
    expect(screen.queryByRole('button', { name: en.player.pause })).toBeNull()
    expect(
      screen.queryByRole('button', { name: new RegExp(en.player.play.split('“')[0]!) }),
    ).toBeNull()
  })
})

describe("a work's finished file", () => {
  it('says which file the rule found, marks its tile, and lets another be chosen', async () => {
    const take = `${FOLDER}\\clip\\v1\\take-2.mp4`
    folder = {
      ...FOUND,
      file: { state: 'found', rule: 'clip/*/*.mp4', relative: 'clip/v1/take-2.mp4', path: take },
    }
    files = SONG_FILES().map((one) =>
      one.relative === 'clip/v1/take-2.mp4' ? { ...one, roles: ['finished'] } : one,
    )
    const { client } = renderApp(`/works/${IDS.song}/files`)
    expect(
      await screen.findByText(
        en.folder.finished.found
          .replace('{{file}}', 'clip/v1/take-2.mp4')
          .replace('{{rule}}', 'clip/*/*.mp4'),
      ),
    ).toBeVisible()
    await settled(client)

    const marked = tileOf('take-2.mp4')
    expect(within(marked).getByLabelText(en.files.role.finished)).toBeVisible()
    expect(
      within(marked).queryByRole('button', { name: en.folder.finished.makeIt }),
      'the finished file is not offered to itself',
    ).toBeNull()
    expect(
      within(tileOf('still.png')).queryByRole('button', { name: en.folder.finished.makeIt }),
      'a still is not what a work is finished as',
    ).toBeNull()

    fireEvent.click(
      within(tileOf('mix-rough.wav')).getByRole('button', { name: en.folder.finished.makeIt }),
    )
    await waitFor(() =>
      expect(backend.argsOf('update_work')).toEqual([
        { id: IDS.song, patch: { file: 'audio-release/v1/mix-rough.wav' } },
      ]),
    )
  })

  it('says a chosen file is gone, and gives the choice back to the rule', async () => {
    folder = {
      ...FOUND,
      file: { state: 'chosenMissing', rule: 'clip/*/*.mp4', relative: 'clip/v1/take-1.mp4' },
    }
    files = SONG_FILES()
    const { client } = renderApp(`/works/${IDS.song}/files`)
    expect(
      await screen.findByText(
        en.folder.finished.chosenMissing.replace('{{file}}', 'clip/v1/take-1.mp4'),
      ),
    ).toBeVisible()
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.folder.finished.backToRule }))
    await waitFor(() =>
      expect(backend.argsOf('update_work')).toEqual([{ id: IDS.song, patch: { file: null } }]),
    )
  })
})

/** The refusal of a file the work already has, as the backend sends it. */
const alreadyThere = (file: WorkFile) =>
  Promise.reject({
    kind: 'refused',
    code: 'asset.alreadyThere',
    message: 'already there',
    params: { name: file.relative ?? file.name, path: file.path },
  })

describe('no file twice (v0.190)', () => {
  it('brings a file the work has no second time, and shows the one it has', async () => {
    folder = FOUND
    const still = onDisk('images/still.png')
    files = [still]
    backend = mockBackend({ ...answers(), attach_asset: () => alreadyThere(still) })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('still.png')
    await settled(client)

    act(() => drop({ payload: { type: 'drop', paths: ['D:/in/still (1).png'], position: AT } }))
    expect(
      await screen.findByText(en.files.alreadyThere.replace('{{name}}', 'images/still.png')),
    ).toBeVisible()
    expect(screen.getAllByText('still.png')).toHaveLength(1)

    fireEvent.click(screen.getByRole('button', { name: en.files.showIt }))
    expect(await screen.findByRole('dialog', { name: 'still.png' })).toBeVisible()
  })

  it('says what a batch skipped, and brings in the rest', async () => {
    folder = FOUND
    const take = onDisk('raw/take.wav')
    files = [take]
    const answering = answers()
    backend = mockBackend({
      ...answering,
      attach_asset: (args) =>
        String(args.source).endsWith('take (1).wav')
          ? alreadyThere(take)
          : answering.attach_asset(args),
    })
    vi.mocked(open).mockResolvedValue(['D:/in/take (1).wav', 'D:/in/notes.txt'])
    const { client } = renderApp(`/works/${IDS.video}/files`)
    // Named twice: in the list, and in the card's player.
    await screen.findAllByText('take.wav')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.files.attach }))
    expect(
      await screen.findByText(
        en.files.someAlreadyThere.replace('{{added}}', '1').replace('{{skipped}}', '1'),
      ),
    ).toBeVisible()
    expect(screen.getByText('raw/take.wav')).toBeVisible()
    expect(await screen.findByText('notes.txt')).toBeVisible()
  })
})

/** The refusal of a file the space has, where the space asks what to do. */
const askedAbout = (code: 'asset.alreadyThere' | 'asset.alreadyInSpace', name: string) =>
  Promise.reject({
    kind: 'refused',
    code,
    message: 'already here',
    params: { name, path: `${ROOT}\\${name}`, ask: true },
  })

describe('what the space asks about (v0.191)', () => {
  /** A backend that asks about the first bringing and takes the second. */
  function asking(code: 'asset.alreadyThere' | 'asset.alreadyInSpace') {
    const answering = answers()
    return mockBackend({
      ...answering,
      attach_asset: (args) =>
        args.twin === null ? askedAbout(code, 'songs/Dusk/take.wav') : answering.attach_asset(args),
    })
  }

  it('links in a file of another work when the person says so', async () => {
    folder = FOUND
    files = []
    backend = asking('asset.alreadyInSpace')
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await settled(client)

    act(() => drop({ payload: { type: 'drop', paths: ['D:/in/take.wav'], position: AT } }))
    const dialog = await screen.findByRole('dialog', {
      name: en.twin.titleOne.replace('{{name}}', 'take.wav'),
    })
    expect(
      within(dialog).getByText(en.twin.inSpace.replace('{{name}}', 'songs/Dusk/take.wav')),
    ).toBeVisible()
    fireEvent.click(within(dialog).getByRole('button', { name: en.twin.link }))

    expect(await screen.findByText('take.wav')).toBeVisible()
    expect(backend.argsOf('attach_asset').map((args) => args.twin)).toEqual([null, 'link'])
  })

  it("offers no link for a file of this work's own, only a copy", async () => {
    folder = FOUND
    files = []
    backend = asking('asset.alreadyThere')
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await settled(client)

    act(() => drop({ payload: { type: 'drop', paths: ['D:/in/take.wav'], position: AT } }))
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).queryByRole('button', { name: en.twin.link })).toBeNull()
    fireEvent.click(within(dialog).getByRole('button', { name: en.twin.copy }))

    await waitFor(() =>
      expect(backend.argsOf('attach_asset').map((args) => args.twin)).toEqual([null, 'copy']),
    )
  })

  it('brings nothing when the person leaves the file out', async () => {
    folder = FOUND
    files = []
    backend = asking('asset.alreadyInSpace')
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await settled(client)

    act(() => drop({ payload: { type: 'drop', paths: ['D:/in/take.wav'], position: AT } }))
    const dialog = await screen.findByRole('dialog')
    fireEvent.click(within(dialog).getByRole('button', { name: en.twin.skip }))

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(backend.argsOf('attach_asset')).toHaveLength(1)
  })
})

describe('naming the files by the template (v0.191)', () => {
  const plan = [
    {
      from: `${FOLDER}\\raw\\img_7fc71227.png`,
      to: `${FOLDER}\\raw\\Harbour lights - still 01.png`,
      from_relative: 'raw/img_7fc71227.png',
      to_relative: 'raw/Harbour lights - still 01.png',
    },
  ]

  it('shows each name as it is and as it will be, and renames them as shown', async () => {
    folder = FOUND
    files = [onDisk('raw/img_7fc71227.png')]
    backend = mockBackend({
      ...answers(),
      rename_plan: () => plan,
      rename_by_template: () => plan.length,
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('img_7fc71227.png')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.naming.open }))
    const dialog = await screen.findByRole('dialog', { name: en.naming.title })
    expect(await within(dialog).findByText('raw/Harbour lights - still 01.png')).toBeVisible()
    expect(within(dialog).getByText('raw/img_7fc71227.png')).toBeVisible()

    fireEvent.click(
      within(dialog).getByRole('button', { name: en.naming.confirm_one.replace('{{count}}', '1') }),
    )
    expect(await screen.findByText(en.naming.renamed_one.replace('{{count}}', '1'))).toBeVisible()
    expect(backend.argsOf('rename_by_template')).toEqual([{ workId: IDS.video, plan }])
  })

  it('says why a shared folder is not named again', async () => {
    folder = FOUND
    files = [onDisk('raw/take.wav')]
    backend = mockBackend({
      ...answers(),
      rename_plan: () =>
        Promise.reject({
          kind: 'refused',
          code: 'naming.sharedFolder',
          message: 'shared',
          params: {},
        }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await settled(client)

    fireEvent.click(await screen.findByRole('button', { name: en.naming.open }))
    const dialog = await screen.findByRole('dialog', { name: en.naming.title })
    expect(await within(dialog).findByText(en.refusal.naming.sharedFolder)).toBeVisible()
  })

  it('says when every file is named by the template already', async () => {
    folder = FOUND
    files = [onDisk('raw/Harbour lights - still 01.png')]
    backend = mockBackend({ ...answers(), rename_plan: () => [] })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await settled(client)

    fireEvent.click(await screen.findByRole('button', { name: en.naming.open }))
    const dialog = await screen.findByRole('dialog', { name: en.naming.title })
    expect(await within(dialog).findByText(en.naming.nothing)).toBeVisible()
    expect(
      within(dialog).getByRole('button', {
        name: en.naming.confirm_other.replace('{{count}}', '0'),
      }),
    ).toBeDisabled()
  })
})

describe("the space's cloud (v0.193)", () => {
  /** What the cloud holds of a file of the work's folder. */
  const held = (relative: string, standing: CloudStanding, preview?: string): CloudMark => ({
    path: `${FOLDER}\\${relative.replaceAll('/', '\\')}`,
    relative,
    size: 1024,
    standing,
    preview,
  })

  it('marks a file the cloud holds, and draws one only there where it was, to look at', async () => {
    folder = FOUND
    files = [onDisk('still.png'), onDisk('notes.md')]
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({
        on: true,
        marks: [
          held('still.png', 'up'),
          held('clip/v1/take-2.mp4', 'onlyThere', 'C:/ws/media/cloud/0a1b.jpg'),
        ],
      }),
      cloud_picture: () => 'C:/ws/media/cloud/large/0a1b.jpg',
      cloud_fetch: () => ({ count: 1, bytes: 1024, skipped: [] }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('take-2.mp4')
    await settled(client)

    expect(within(tileOf('still.png')).getByLabelText(en.cloud.mark.up)).toBeVisible()
    // Freed: drawn by the picture kept of it, among the work's videos.
    const ghost = tileOf('take-2.mp4')
    expect(within(ghost).getByLabelText(en.cloud.mark.onlyThere)).toBeVisible()
    expect(within(ghost).getByRole('img', { name: 'take-2.mp4' })).toHaveAttribute(
      'src',
      expect.stringContaining('0a1b.jpg'),
    )
    expect(headings()).toContain(`${en.files.category.video} · 1`)

    // A click opens it in the viewer, by the large picture its cloud keeps,
    // rather than bringing a clip down to see what it is (v0.221).
    fireEvent.click(
      within(ghost).getByRole('button', {
        name: en.cloud.viewNamed.replace('{{name}}', 'take-2.mp4'),
      }),
    )
    const viewer = await screen.findByRole('dialog', { name: 'take-2.mp4' })
    await waitFor(() =>
      expect(within(viewer).getByRole('img', { name: 'take-2.mp4' })).toHaveAttribute(
        'src',
        expect.stringContaining('large'),
      ),
    )
    expect(backend.argsOf('cloud_picture')).toEqual([
      { path: `${FOLDER}\\clip\\v1\\take-2.mp4`, language: 'en' },
    ])
    expect(backend.argsOf('cloud_fetch')).toEqual([])
    expect(within(viewer).queryByRole('button', { name: en.folder.reveal })).toBeNull()

    // Download beside it brings it back.
    fireEvent.click(within(viewer).getByRole('button', { name: en.cloud.download }))
    await waitFor(() =>
      expect(backend.argsOf('cloud_fetch')).toEqual([
        { paths: [`${FOLDER}\\clip\\v1\\take-2.mp4`], language: 'en' },
      ]),
    )
  })

  it('brings a file only in the cloud back from its tile without opening it', async () => {
    folder = FOUND
    files = []
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({
        on: true,
        marks: [held('take-2.mp4', 'onlyThere', 'C:/ws/media/cloud/0a1b.jpg')],
      }),
      cloud_fetch: () => ({ count: 1, bytes: 1024, skipped: [] }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('take-2.mp4')
    await settled(client)

    fireEvent.click(within(tileOf('take-2.mp4')).getByRole('button', { name: en.cloud.menu.fetch }))

    await waitFor(() =>
      expect(backend.argsOf('cloud_fetch')).toEqual([
        { paths: [`${FOLDER}\\take-2.mp4`], language: 'en' },
      ]),
    )
    expect(screen.queryByRole('dialog', { name: 'take-2.mp4' })).toBeNull()
  })

  it('says so when the cloud keeps no picture of a file, and asks it nothing of a text', async () => {
    folder = FOUND
    files = []
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({ on: true, marks: [held('notes.md', 'onlyThere')] }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    fireEvent.click(
      within(tileOf('notes.md')).getByRole('button', {
        name: en.cloud.viewNamed.replace('{{name}}', 'notes.md'),
      }),
    )
    const viewer = await screen.findByRole('dialog', { name: 'notes.md' })
    expect(within(viewer).getByText(en.viewer.cloudNoPicture)).toBeVisible()
    expect(within(viewer).getByRole('button', { name: en.cloud.download })).toBeEnabled()
    expect(backend.argsOf('cloud_picture')).toEqual([])
    expect(backend.argsOf('cloud_pictures_first')).toEqual([])
  })

  it('asks the cloud first for the pictures of the tiles on the screen', async () => {
    // Every tile watched is on the screen at once.
    class Seeing {
      private readonly told: IntersectionObserverCallback
      constructor(told: IntersectionObserverCallback) {
        this.told = told
      }
      observe(target: Element) {
        queueMicrotask(() =>
          this.told(
            [{ target, isIntersecting: true } as IntersectionObserverEntry],
            this as unknown as IntersectionObserver,
          ),
        )
      }
      unobserve() {}
      disconnect() {}
    }
    vi.stubGlobal('IntersectionObserver', Seeing)
    onTestFinished(() => void vi.unstubAllGlobals())
    folder = FOUND
    files = []
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({
        on: true,
        marks: [
          held('v1/scenes/raven.png', 'onlyThere'),
          held('v1/video/hd/take.mp4', 'onlyThere'),
          held('v1/scenes/kept.png', 'onlyThere', 'C:/ws/media/cloud/0a1b.jpg'),
          held('mix/take.wav', 'onlyThere'),
        ],
      }),
      cloud_pictures_first: () => null,
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('raven.png')
    await settled(client)

    // In one call, gathered: the picture and the video still without a
    // picture - not the one that has its own, nor a sound.
    await waitFor(() => expect(backend.argsOf('cloud_pictures_first')).toHaveLength(1))
    const [asked] = backend.argsOf('cloud_pictures_first')
    expect([...(asked?.paths as string[])].sort()).toEqual([
      `${FOLDER}\\v1\\scenes\\raven.png`,
      `${FOLDER}\\v1\\video\\hd\\take.mp4`,
    ])
  })

  it('draws the files only the cloud holds when the folder has none left', async () => {
    // A work freed whole: nothing on the disk, everything in the cloud. The
    // tab is not empty - the files are there to look at and bring back.
    folder = FOUND
    files = []
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({
        on: true,
        marks: [
          held('still.png', 'onlyThere', 'C:/ws/media/cloud/0a1b.jpg'),
          held('notes.md', 'onlyThere'),
        ],
      }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    expect(screen.queryByText(en.files.empty)).toBeNull()
    expect(screen.queryByText(en.files.emptyNoCover)).toBeNull()
    for (const name of ['still.png', 'notes.md']) {
      expect(
        within(tileOf(name)).getByRole('button', {
          name: en.cloud.viewNamed.replace('{{name}}', name),
        }),
      ).toBeVisible()
    }
  })

  it('promises nothing of a cover to a work that has none', async () => {
    folder = FOUND
    files = [onDisk('notes.md'), onDisk('lyrics.txt')]
    backend = mockBackend({ ...answers(), work_cloud: () => ({ on: true, marks: [] }) })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.cloud.freeWork }))
    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent(en.cloud.freeWorkTitle_other.replace('{{count}}', '2'))
    expect(question).not.toHaveTextContent(en.cloud.freeWorkKeepsCover)
  })

  it("frees the work's space, all but the cover, once asked", async () => {
    folder = FOUND
    files = [onDisk('still.png', { roles: ['cover'] }), onDisk('notes.md'), onDisk('lyrics.txt')]
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({ on: true, marks: [] }),
      cloud_send: () => ({ count: 2, bytes: 2048, skipped: [] }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.cloud.freeWork }))
    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent(en.cloud.freeWorkTitle_other.replace('{{count}}', '2'))
    // The work has a cover, so the question says it stays.
    expect(question).toHaveTextContent(en.cloud.freeWorkKeepsCover)
    fireEvent.click(within(question).getByRole('button', { name: en.cloud.freeWorkConfirm }))
    await waitFor(() => expect(backend.argsOf('cloud_send')).toHaveLength(1))
    const [{ request }] = backend.argsOf('cloud_send') as [{ request: CloudSend }]
    expect(request.paths).toEqual([`${FOLDER}\\notes.md`, `${FOLDER}\\lyrics.txt`])
    expect(request.free).toBe(true)
    // A text has no picture to keep: it is freed and drawn by its kind.
    expect(request.previews).toEqual([])
  })

  it('says how far a file on its way has gone, and stops it from its menu', async () => {
    folder = FOUND
    files = [onDisk('notes.md')]
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({ on: true, marks: [] }),
      cloud_transfers: () => [
        {
          id: 't-1',
          written: 'songs/Harbour lights/notes.md',
          direction: 'up',
          free: false,
          size: 1024,
          state: 'running',
          share: 0.4,
          path: `${FOLDER}\\notes.md`,
        },
      ],
      cloud_cancel: () => null,
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    expect(
      await within(tileOf('notes.md')).findByLabelText(en.cloud.mark.goingUp),
    ).toHaveTextContent('40%')
    fireEvent.contextMenu(tileOf('notes.md'))
    expect(screen.queryByRole('menuitem', { name: en.cloud.menu.free })).toBeNull()
    fireEvent.click(await screen.findByRole('menuitem', { name: en.cloud.menu.stopUp }))
    await waitFor(() => expect(backend.argsOf('cloud_cancel')).toEqual([{ id: 't-1' }]))
  })

  it('marks a copy following its file, and leaves it where it is from its menu', async () => {
    folder = FOUND
    files = [onDisk('takes/notes.md')]
    const move = (state: 'waiting' | 'running' | 'failed') => ({
      id: 'm-1',
      written: 'songs/Harbour lights/takes/notes.md',
      direction: 'move' as const,
      moved_from: 'songs/Harbour lights/notes.md',
      free: false,
      size: 1024,
      state,
      error:
        state === 'failed'
          ? { kind: 'refused', code: 'cloud.cannotMove', message: '', params: { plugin: 'mega' } }
          : undefined,
      path: `${FOLDER}\\takes\\notes.md`,
    })
    let now = move('waiting')
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({ on: true, marks: [held('takes/notes.md', 'up')] }),
      cloud_transfers: () => [now],
      cloud_cancel: () => null,
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    expect(
      await within(tileOf('notes.md')).findByLabelText(en.cloud.mark.waitingMove),
    ).toBeVisible()
    fireEvent.contextMenu(tileOf('notes.md'))
    expect(screen.queryByRole('menuitem', { name: en.cloud.menu.retry })).toBeNull()
    fireEvent.click(await screen.findByRole('menuitem', { name: en.cloud.menu.stopMove }))
    await waitFor(() => expect(backend.argsOf('cloud_cancel')).toEqual([{ id: 'm-1' }]))

    // Failed, it says why, and may be tried again.
    now = move('failed')
    await client.invalidateQueries()
    await settled(client)
    expect(
      await within(tileOf('notes.md')).findByLabelText(
        en.cloud.mark.failedMove.replace(
          '{{reason}}',
          en.refusal.cloud.cannotMove.replace('{{plugin}}', 'mega'),
        ),
      ),
    ).toBeVisible()
    fireEvent.contextMenu(tileOf('notes.md'))
    expect(await screen.findByRole('menuitem', { name: en.cloud.menu.retry })).toBeVisible()
    expect(screen.getByRole('menuitem', { name: en.cloud.menu.stopMove })).toBeVisible()
  })

  it('offers no cloud to a space that keeps none', async () => {
    folder = FOUND
    files = [onDisk('notes.md')]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    expect(screen.queryByRole('button', { name: en.cloud.freeWork })).toBeNull()
    fireEvent.contextMenu(tileOf('notes.md'))
    await screen.findByRole('menuitem', { name: en.files.menu.rename })
    expect(screen.queryByRole('menuitem', { name: en.cloud.menu.send })).toBeNull()
  })
})

describe('files chosen together (v0.201)', () => {
  const boxOf = (name: string) =>
    screen.getByRole('checkbox', { name: en.files.select.one.replace('{{name}}', name) })
  const bar = () => screen.getByRole('toolbar', { name: en.files.select.bar })

  async function open3() {
    folder = FOUND
    files = [onDisk('a.png'), onDisk('b.png'), onDisk('c.md'), onDisk('d.md')]
    backend = mockBackend({ ...answers(), work_cloud: () => ({ on: true, marks: [] }) })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('d.md')
    await settled(client)
    // One view, so the order shown is the order of the files.
    fireEvent.click(screen.getByRole('radio', { name: en.files.view.list }))
    return client
  }

  it('chooses by the box, Ctrl and Shift, and stands a bar in for the toolbar', async () => {
    await open3()
    expect(screen.queryByRole('toolbar', { name: en.files.select.bar })).toBeNull()

    fireEvent.click(boxOf('a.png'))
    expect(bar()).toHaveTextContent(
      en.files.select.count_one.replace('{{count}}', '1').replace('{{size}}', ''),
    )
    // The arrangement gives way to the choice while it lasts.
    expect(screen.queryByRole('toolbar', { name: en.files.arrange })).toBeNull()

    // Shift runs from the last one chosen to this one, the files between
    // it and this one with it, and opens nothing.
    fireEvent.click(screen.getByRole('button', { name: /c\.md/ }), { shiftKey: true })
    for (const name of ['a.png', 'b.png', 'c.md']) expect(boxOf(name)).toBeChecked()
    expect(boxOf('d.md')).not.toBeChecked()
    expect(screen.queryByRole('dialog')).toBeNull()

    // Ctrl with a press chooses one more, and lets go of one chosen.
    fireEvent.click(screen.getByRole('button', { name: /d\.md/ }), { ctrlKey: true })
    fireEvent.click(screen.getByRole('button', { name: /b\.png/ }), { ctrlKey: true })
    expect(boxOf('d.md')).toBeChecked()
    expect(boxOf('b.png')).not.toBeChecked()

    fireEvent.click(within(bar()).getByRole('button', { name: en.files.select.clear }))
    expect(screen.queryByRole('toolbar', { name: en.files.select.bar })).toBeNull()
    expect(screen.getByRole('toolbar', { name: en.files.arrange })).toBeVisible()
  })

  it('chooses every file shown by Ctrl+A on any layout, and lets go by Escape', async () => {
    await open3()
    const list = screen.getByRole('button', { name: /a\.png/ })
    list.focus()
    // A Russian layout: the key is the Cyrillic letter, its place is A.
    fireEvent.keyDown(list, { key: 'ф', code: 'KeyA', ctrlKey: true })
    for (const name of ['a.png', 'b.png', 'c.md', 'd.md']) expect(boxOf(name)).toBeChecked()
    expect(bar()).toHaveTextContent(
      en.files.select.count_other.replace('{{count}}', '4').replace('{{size}}', ''),
    )
    fireEvent.keyDown(list, { key: 'Escape', code: 'Escape' })
    expect(screen.queryByRole('toolbar', { name: en.files.select.bar })).toBeNull()
  })

  it('moves the files chosen into a folder, and marks the pictures among them as candidates', async () => {
    await open3()
    for (const name of ['a.png', 'b.png', 'c.md']) fireEvent.click(boxOf(name))

    // Two of the three are pictures: the gesture says how many it takes.
    fireEvent.click(
      within(bar()).getByRole('button', {
        name: en.files.select.some
          .replace('{{action}}', en.files.select.candidates)
          .replace('{{count}}', '2'),
      }),
    )
    await waitFor(() =>
      expect(backend.argsOf('mark_candidates')).toEqual([
        { workId: IDS.video, paths: [`${FOLDER}\\a.png`, `${FOLDER}\\b.png`] },
      ]),
    )
    await waitFor(() =>
      expect(screen.queryByRole('toolbar', { name: en.files.select.bar })).toBeNull(),
    )

    for (const name of ['a.png', 'c.md']) fireEvent.click(boxOf(name))
    fireEvent.click(within(bar()).getByRole('button', { name: en.files.select.move }))
    const asked = await screen.findByRole('dialog')
    fireEvent.change(within(asked).getByRole('textbox'), { target: { value: ' old/takes ' } })
    fireEvent.click(within(asked).getByRole('button', { name: en.files.select.moveConfirm }))
    await waitFor(() =>
      expect(backend.argsOf('move_work_files')).toEqual([
        {
          workId: IDS.video,
          paths: [`${FOLDER}\\a.png`, `${FOLDER}\\c.md`],
          into: 'old/takes',
        },
      ]),
    )
  })

  it('sends the files chosen to the cloud, and keeps a file there already out of it', async () => {
    folder = FOUND
    files = [onDisk('a.png'), onDisk('c.md')]
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({
        on: true,
        marks: [
          {
            path: `${FOLDER}\\a.png`,
            relative: 'a.png',
            size: 1024,
            standing: 'up',
          },
        ],
      }),
      cloud_send: () => ({ count: 1, bytes: 1024, skipped: [] }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('c.md')
    await settled(client)
    for (const name of ['a.png', 'c.md']) fireEvent.click(boxOf(name))

    // In the cloud already, a.png is not sent again; it moves with its copy
    // there (v0.257), so the move is for both.
    expect(within(bar()).getByRole('button', { name: en.files.select.move })).toBeVisible()
    fireEvent.click(
      within(bar()).getByRole('button', {
        name: en.files.select.some
          .replace('{{action}}', en.files.select.send)
          .replace('{{count}}', '1'),
      }),
    )
    await waitFor(() => expect(backend.argsOf('cloud_send')).toHaveLength(1))
    const [{ request }] = backend.argsOf('cloud_send') as [{ request: CloudSend }]
    expect(request.paths).toEqual([`${FOLDER}\\c.md`])
    expect(request.free).toBe(false)
  })
})

describe('choosing by the keyboard, a band, and more gestures for the files chosen (v0.263)', () => {
  const boxOf = (name: string) =>
    screen.getByRole('checkbox', { name: en.files.select.one.replace('{{name}}', name) })
  const bar = () => screen.getByRole('toolbar', { name: en.files.select.bar })
  const opener = (name: string) => screen.getByRole('button', { name: new RegExp(`^${name}`) })
  const held = (relative: string, standing: CloudStanding): CloudMark => ({
    path: `${FOLDER}\\${relative.replaceAll('/', '\\')}`,
    relative,
    size: 1024,
    standing,
  })

  async function openList(
    more: Parameters<typeof mockBackend>[0] = {},
    names = ['a.png', 'b.png', 'c.md', 'd.md'],
  ) {
    folder = FOUND
    files = names.map((name) => onDisk(name))
    backend = mockBackend({ ...answers(), work_cloud: () => ({ on: true, marks: [] }), ...more })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText(names[names.length - 1]!)
    await settled(client)
    fireEvent.click(screen.getByRole('radio', { name: en.files.view.list }))
    return client
  }

  it('walks the files by the arrows, chooses by Space, and runs by Shift', async () => {
    await openList()
    opener('a.png').focus()

    fireEvent.keyDown(document.activeElement!, { key: 'ArrowDown', code: 'ArrowDown' })
    expect(document.activeElement).toBe(opener('b.png'))
    // Walking chooses nothing; Space chooses the file stood on, and opens
    // nothing, let go or not.
    expect(screen.queryByRole('toolbar', { name: en.files.select.bar })).toBeNull()
    fireEvent.keyDown(document.activeElement!, { key: ' ', code: 'Space' })
    fireEvent.keyUp(document.activeElement!, { key: ' ', code: 'Space' })
    expect(boxOf('b.png')).toBeChecked()
    expect(screen.queryByRole('dialog')).toBeNull()

    // Shift and the arrows: the run from b.png grows, and shrinks back.
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowDown', shiftKey: true })
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowDown', shiftKey: true })
    for (const name of ['b.png', 'c.md', 'd.md']) expect(boxOf(name)).toBeChecked()
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowUp', shiftKey: true })
    expect(boxOf('d.md')).not.toBeChecked()
    expect(boxOf('c.md')).toBeChecked()
    expect(document.activeElement).toBe(opener('c.md'))

    // Home and End reach the ends; past them nothing moves.
    fireEvent.keyDown(document.activeElement!, { key: 'Home' })
    expect(document.activeElement).toBe(opener('a.png'))
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowUp' })
    expect(document.activeElement).toBe(opener('a.png'))
    expect(boxOf('a.png')).not.toBeChecked()
  })

  it('chooses what a band drawn from an empty spot touches', async () => {
    await openList()
    const region = screen.getByLabelText(en.card.tab.files)
    const rows = ['a.png', 'b.png', 'c.md', 'd.md'].map((name) =>
      opener(name).closest<HTMLElement>('[data-file-key]'),
    )
    // The rows as the screen would stand them, 30 pixels apart.
    rows.forEach((row, at) => {
      row!.getBoundingClientRect = () =>
        ({
          left: 0,
          right: 400,
          top: at * 30,
          bottom: at * 30 + 28,
          width: 400,
          height: 28,
        }) as DOMRect
    })
    const empty =
      region.querySelector<HTMLElement>('[data-file-key]')!.parentElement!.parentElement!
    fireEvent.pointerDown(empty, { button: 0, pointerId: 1, clientX: 450, clientY: 20 })
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 300, clientY: 70 })
    expect(document.querySelector('[data-choice-band]')).not.toBeNull()
    for (const name of ['a.png', 'b.png', 'c.md']) expect(boxOf(name)).toBeChecked()
    expect(boxOf('d.md')).not.toBeChecked()
    fireEvent.pointerUp(window, { pointerId: 1, clientX: 300, clientY: 70 })
    expect(document.querySelector('[data-choice-band]')).toBeNull()
    expect(boxOf('a.png')).toBeChecked()
  })

  it('brings back from the cloud and stops on their way the files chosen', async () => {
    folder = FOUND
    files = [onDisk('a.png'), onDisk('c.md')]
    backend = mockBackend({
      ...answers(),
      work_cloud: () => ({
        on: true,
        marks: [held('ghost.png', 'onlyThere'), held('far.png', 'onlyThere')],
      }),
      cloud_transfers: () => [
        {
          id: 't-1',
          written: 'songs/Harbour lights/c.md',
          direction: 'up',
          free: false,
          size: 1024,
          state: 'waiting',
          path: `${FOLDER}\\c.md`,
        },
      ],
      cloud_fetch: () => ({ count: 2, bytes: 2048, skipped: [] }),
      cloud_cancel: () => null,
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('c.md')
    await settled(client)
    fireEvent.click(screen.getByRole('radio', { name: en.files.view.list }))

    for (const name of ['ghost.png', 'far.png', 'c.md']) fireEvent.click(boxOf(name))
    fireEvent.click(
      within(bar()).getByRole('button', {
        name: en.files.select.some
          .replace('{{action}}', en.files.select.stop)
          .replace('{{count}}', '1'),
      }),
    )
    await waitFor(() => expect(backend.argsOf('cloud_cancel')).toEqual([{ id: 't-1' }]))

    for (const name of ['ghost.png', 'far.png']) fireEvent.click(boxOf(name))
    fireEvent.click(within(bar()).getByRole('button', { name: en.files.select.fetch }))
    await waitFor(() =>
      expect(backend.argsOf('cloud_fetch')).toEqual([
        { paths: [`${FOLDER}\\far.png`, `${FOLDER}\\ghost.png`], language: 'en' },
      ]),
    )
  })

  it('renames the files chosen by a name and a number, and says a name taken', async () => {
    await openList({ rename_chosen: () => 2 }, ['a.png', 'b.png', 'c.md', 'Take 2.md'])
    for (const name of ['a.png', 'c.md']) fireEvent.click(boxOf(name))
    fireEvent.click(within(bar()).getByRole('button', { name: en.files.select.rename }))
    const asked = await screen.findByRole('dialog')
    const name = within(asked).getByRole('textbox', { name: en.files.rename.name })

    // A name another file of the folder has holds the rename back.
    fireEvent.change(name, { target: { value: 'Take' } })
    expect(within(asked).getByRole('alert')).toHaveTextContent(
      en.files.rename.taken_one.replace('{{count}}', '1'),
    )
    const go = () =>
      within(asked).getByRole('button', {
        name: en.files.rename.confirm_other.replace('{{count}}', '2'),
      })
    expect(go()).toBeDisabled()

    fireEvent.change(name, { target: { value: 'Shot' } })
    expect(within(asked).getByText('Shot 1.png')).toBeVisible()
    expect(within(asked).getByText('Shot 2.md')).toBeVisible()
    fireEvent.click(go())
    await waitFor(() =>
      expect(backend.argsOf('rename_chosen')).toEqual([
        {
          workId: IDS.video,
          plan: [
            {
              from: `${FOLDER}\\a.png`,
              to: `${FOLDER}\\Shot 1.png`,
              from_relative: 'a.png',
              to_relative: 'Shot 1.png',
            },
            {
              from: `${FOLDER}\\c.md`,
              to: `${FOLDER}\\Shot 2.md`,
              from_relative: 'c.md',
              to_relative: 'Shot 2.md',
            },
          ],
        },
      ]),
    )
    await waitFor(() =>
      expect(screen.queryByRole('toolbar', { name: en.files.select.bar })).toBeNull(),
    )
  })
})

describe('finding a file by its name (v0.202)', () => {
  it('shows the files whose name or folder has the words, and says when none has', async () => {
    folder = FOUND
    files = SONG_FILES()
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)

    const search = screen.getByRole('searchbox', { name: en.files.search })
    // The list itself: the finished file is named in the folder's line too.
    const list = () => within(screen.getByLabelText(en.card.tab.files))
    fireEvent.change(search, { target: { value: 'MIX' } })
    expect(list().getByText('mix-final.wav')).toBeVisible()
    expect(list().queryByText('notes.md')).toBeNull()

    // A folder's name finds what lies in it.
    fireEvent.change(search, { target: { value: 'clip/' } })
    expect(list().getByText('take-2.mp4')).toBeVisible()
    expect(list().queryByText('mix-final.wav')).toBeNull()

    fireEvent.change(search, { target: { value: 'lanterns' } })
    expect(screen.getByText(en.files.noneNamed.replace('{{query}}', 'lanterns'))).toBeVisible()
    fireEvent.keyDown(search, { key: 'Escape' })
    expect(list().getByText('notes.md')).toBeVisible()
  })
})

describe('what a clip says of itself (v0.202)', () => {
  it('lists the length, the encoding and the sound of a clip the window cannot draw', async () => {
    folder = FOUND
    files = [onDisk('clip/raw.mkv')]
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('raw.mkv')
    await settled(client)

    fireEvent.click(
      screen.getByRole('button', { name: en.picture.look.replace('{{name}}', 'raw.mkv') }),
    )
    const viewer = await screen.findByRole('dialog', { name: 'raw.mkv' })
    const row = (label: string) =>
      within(viewer).getByText(label, { selector: 'dt' }).nextElementSibling?.textContent
    await within(viewer).findByText(en.viewer.length, { selector: 'dt' })
    expect(row(en.viewer.length)).toBe('2:05')
    expect(row(en.viewer.frame)).toBe('1920×1080')
    expect(row(en.viewer.encoding)).toBe('H.264 · AAC')
    expect(row(en.viewer.sound)).toBe('48 kHz · stereo')
  })
})

describe('a picture pasted into the tab (v0.202)', () => {
  /** A clipboard's picture, pasted with Ctrl+V where `target` is. */
  function paste(file: File, target: EventTarget = window) {
    const event = new Event('paste', { bubbles: true, cancelable: true })
    Object.defineProperty(event, 'clipboardData', { value: { files: [file] } })
    target.dispatchEvent(event)
    return event
  }

  it("comes in as the work's file, and a paste into a box stays the box's", async () => {
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    const frame = new File([new Uint8Array([1, 2, 3])], 'frame.png', { type: 'image/png' })
    const search = screen.getByRole('searchbox', { name: en.files.search })
    expect(paste(frame, search).defaultPrevented).toBe(false)
    // Text is the box's business, whatever the window is open on.
    expect(paste(new File(['words'], 'words.txt', { type: 'text/plain' })).defaultPrevented).toBe(
      false,
    )

    expect(paste(frame).defaultPrevented).toBe(true)
    await waitFor(() => expect(backend.argsOf('paste_asset')).toHaveLength(1))
    expect(backend.argsOf('paste_asset')[0]).toEqual({
      bytes: [1, 2, 3],
      name: 'frame.png',
      asset: { work_id: IDS.video },
      twin: null,
    })
    expect(
      await screen.findByText(en.files.attached.replace('{{name}}', 'frame.png')),
    ).toBeVisible()
  })
})

describe('a cover from a frame of a clip (v0.202)', () => {
  it('makes the frame the clip is stopped at the cover, as a new file of the work', async () => {
    folder = FOUND
    files = SONG_FILES()
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('take-2.mp4')
    await settled(client)

    fireEvent.click(
      screen.getByRole('button', {
        name: en.picture.look.replace('{{name}}', 'take-2.mp4'),
      }),
    )
    const viewer = await screen.findByRole('dialog', { name: 'take-2.mp4' })
    const button = within(viewer).getByRole('button', { name: en.viewer.frameCover })
    // Taken only once the clip is known to have a picture.
    await waitFor(() => expect(button).toBeEnabled())
    fireEvent.click(button)

    await waitFor(() => expect(backend.argsOf('paste_asset')).toHaveLength(1))
    expect(backend.argsOf('paste_asset')[0]).toEqual({
      bytes: [9, 9],
      name: 'take-2-frame-0-12.jpg',
      asset: { work_id: IDS.video, kind: 'cover' },
      twin: null,
    })
    expect(await screen.findByText(en.files.menu.coverSet)).toBeVisible()
  })
})

describe('a file carried onto a folder (v0.202)', () => {
  it('moves into the folder it is let go on', async () => {
    folder = FOUND
    files = SONG_FILES()
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('notes.md')
    await settled(client)
    const bar = screen.getByRole('toolbar', { name: en.files.arrange })
    fireEvent.click(within(bar).getByRole('radio', { name: en.files.groupBy.place }))

    // The folder's group is where a carried file lands.
    const clip = screen.getByRole('heading', { name: 'clip/v1 · 1' }).closest('section')!
    expect(clip).toHaveAttribute('data-folder-drop', 'clip/v1')
    const drawn = document.elementFromPoint
    document.elementFromPoint = () => clip
    try {
      const at = (type: string, x: number) =>
        window.dispatchEvent(new MouseEvent(type, { clientX: x, clientY: 10 }))
      const sound = screen.getByRole('button', {
        name: en.player.play.replace('{{name}}', 'mix-rough.wav'),
      })
      fireEvent.pointerDown(sound, {
        button: 0,
        pointerType: 'mouse',
        clientX: 10,
        clientY: 10,
      })
      act(() => at('pointermove', 60))
      expect(within(clip).getByText(en.files.carry.moveHere)).toBeVisible()
      act(() => at('pointerup', 60))
    } finally {
      document.elementFromPoint = drawn
    }
    await waitFor(() =>
      expect(backend.argsOf('move_work_files')).toEqual([
        {
          workId: IDS.video,
          paths: [`${FOLDER}\\audio-release\\v1\\mix-rough.wav`],
          into: 'clip/v1',
        },
      ]),
    )
  })
})

describe('files carried out of the window (v0.202)', () => {
  it('are not taken back in while they are on their way out', async () => {
    let finish: (dropped: boolean) => void = () => {}
    backend = mockBackend({
      ...answers(),
      drag_files_out: () =>
        new Promise<boolean>((resolve) => {
          finish = resolve
        }),
    })
    const { client } = renderApp(`/works/${IDS.video}/files`)
    await screen.findByText('lanterns-cover.png')
    await settled(client)

    let going: Promise<void> = Promise.resolve()
    act(() => {
      going = dragOut([`${FOLDER}\\notes.md`])
    })
    await waitFor(() => expect(backend.argsOf('drag_files_out')).toHaveLength(1))
    // Held over kilna by a slip of the hand: its own file, not a new one.
    act(() => drop({ payload: { type: 'over', paths: [], position: AT } }))
    expect(screen.queryAllByText(en.files.dropHere)).toHaveLength(0)
    act(() => drop({ payload: { type: 'drop', paths: [`${FOLDER}\\notes.md`], position: AT } }))
    await act(async () => {
      finish(true)
      await going
    })
    expect(backend.argsOf('attach_asset')).toEqual([])

    // Once it is out, a file dropped on the window comes in as ever.
    act(() => drop({ payload: { type: 'drop', paths: ['D:/in/take.mov'], position: AT } }))
    await waitFor(() => expect(backend.argsOf('attach_asset')).toHaveLength(1))
  })
})
