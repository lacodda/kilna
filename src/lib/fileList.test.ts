import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import type { Asset, WorkFile } from '@/lib/api/types'
import { extensionOf } from '@/lib/media'
import {
  arrange,
  assetName,
  categoryOf,
  DEFAULT_LOOK,
  ELSEWHERE_PLACE,
  entryOfWorkFile,
  liesUnder,
  MEDIA_PLACE,
  loadLook,
  neighbour,
  OPENABLE,
  opensInSystem,
  saveLook,
  sightOf,
  TEXTS,
  type FileEntry,
  type FilesLook,
} from '@/lib/fileList'

/*
 * A work's files as a list (FR-14): the four categories, the two ways of
 * gathering them, the sorts, and the look a person keeps.
 */

const entry = (name: string, extra: Partial<FileEntry> = {}): FileEntry => ({
  key: name,
  name,
  path: `C:/media/${name}`,
  ending: extensionOf(name),
  category: categoryOf(name),
  place: '',
  roles: [],
  size: 0,
  lies: 'folder',
  ...extra,
})

const look = (extra: Partial<FilesLook> = {}): FilesLook => ({ ...DEFAULT_LOOK, ...extra })
const names = (entries: FileEntry[]) => entries.map((one) => one.name)

describe('a file', () => {
  it('is a picture, a sound, a clip or something else, by its ending', () => {
    for (const [name, category] of [
      ['cover.PNG', 'image'],
      ['logo.svg', 'image'],
      ['scan.bmp', 'image'],
      ['mix.flac', 'audio'],
      ['take.opus', 'audio'],
      ['clip.mkv', 'video'],
      ['old.avi', 'video'],
      ['lyrics.txt', 'other'],
      ['subs.srt', 'other'],
      ['brief.pdf', 'other'],
      ['stems.zip', 'other'],
      ['README', 'other'],
    ] as const) {
      expect(categoryOf(name), name).toBe(category)
    }
  })

  it('of the one list is placed by the folder it is in, or by where it lies outside it', () => {
    const file: WorkFile = {
      key: 'C:/media/songs/x/scenes/take 2/v1.mp4',
      path: 'C:/media/songs/x/scenes/take 2/v1.mp4',
      name: 'v1.mp4',
      lies: 'folder',
      relative: 'scenes/take 2/v1.mp4',
      size: 10,
      modified: '2026-11-02T10:00:00Z',
      missing: false,
      roles: ['finished'],
      also: ['v1.mp4'],
    }
    const at = entryOfWorkFile(file)
    expect([at.name, at.place, at.category, at.roles, at.also]).toEqual([
      'v1.mp4',
      'scenes/take 2',
      'video',
      ['finished'],
      ['v1.mp4'],
    ])
    expect(entryOfWorkFile({ ...file, relative: 'final.mp4' }).place).toBe('')

    // A copy kilna keeps is read by the name it arrived under: the name it
    // is stored as is the workspace's own, and may have no ending.
    const asset = {
      id: 'a1',
      kind: 'cover',
      path: 'C:/ws/media/a1',
      label: 'The one we chose',
      original_name: 'Final cover.png',
    } as Asset
    const kept = entryOfWorkFile({
      ...file,
      key: 'a1',
      path: asset.path,
      name: 'The one we chose',
      lies: 'media',
      relative: undefined,
      asset,
      roles: ['cover'],
      also: [],
    })
    expect([kept.key, kept.name, kept.ending, kept.category, kept.place]).toEqual([
      'a1',
      'The one we chose',
      'png',
      'image',
      MEDIA_PLACE,
    ])
    expect(entryOfWorkFile({ ...file, lies: 'elsewhere', relative: undefined }).place).toBe(
      ELSEWHERE_PLACE,
    )
    expect(assetName({ id: 'a1', label: null, original_name: null })).toBe('a1')
  })
})

describe('the files arranged', () => {
  const files = [
    entry('take 10.mp4', { place: 'scenes', size: 30, modified: '2026-11-03T00:00:00Z' }),
    entry('take 2.mp4', { place: 'scenes', size: 50, modified: '2026-11-01T00:00:00Z' }),
    entry('Cover.png', { size: 20, modified: '2026-11-02T00:00:00Z' }),
    entry('mix.wav', { place: 'raw', size: 900 }),
    entry('notes.txt', { size: 1, modified: '2026-10-01T00:00:00Z' }),
  ]

  it('are gathered by what they are, in the order pictures, sound, clips, the rest', () => {
    const groups = arrange(files, look())
    expect(groups.map((group) => group.key)).toEqual(['image', 'audio', 'video', 'other'])
    // By name the way names are read: 2 before 10.
    expect(names(groups[2]!.entries)).toEqual(['take 2.mp4', 'take 10.mp4'])
  })

  it("are gathered by where they lie, the work's own folder first", () => {
    const groups = arrange(files, look({ group: 'place' }))
    expect(groups.map((group) => group.key)).toEqual(['', 'raw', 'scenes'])
    expect(names(groups[0]!.entries)).toEqual(['Cover.png', 'notes.txt'])
  })

  it("stand outside the work's folder last: the space's copies, then anywhere else", () => {
    const groups = arrange(
      [
        entry('a.png', { place: ELSEWHERE_PLACE, lies: 'elsewhere' }),
        entry('b.png', { place: MEDIA_PLACE, lies: 'media' }),
        entry('c.png', { place: 'raw' }),
        entry('d.png', { place: 'v10' }),
        entry('e.png', { place: 'v2' }),
        entry('f.png'),
      ],
      look({ group: 'place' }),
    )
    expect(groups.map((group) => group.key)).toEqual([
      '',
      'raw',
      'v2',
      'v10',
      MEDIA_PLACE,
      ELSEWHERE_PLACE,
    ])
  })

  it('keep the order given for places, and show a place nobody ordered after it', () => {
    const attached = [
      entry('b.png', { place: 'frame' }),
      entry('a.png', { place: 'cover' }),
      entry('c.png', { place: 'something new' }),
    ]
    const groups = arrange(attached, look({ group: 'place' }), ['cover', 'candidate', 'frame'])
    expect(groups.map((group) => group.key)).toEqual(['cover', 'frame', 'something new'])
  })

  it('show only the ticked categories, and all of them when none is ticked', () => {
    expect(arrange(files, look({ only: ['video', 'audio'] })).map((group) => group.key)).toEqual([
      'audio',
      'video',
    ])
    expect(arrange(files, look({ only: [] })).flatMap((group) => group.entries)).toHaveLength(5)
    // A category with nothing in it leaves no heading behind.
    expect(arrange([entry('a.png')], look()).map((group) => group.key)).toEqual(['image'])
  })

  it('sort by size, by date and by category, either way', () => {
    const flat = (extra: Partial<FilesLook>) =>
      // One group, so the order read is the sort's alone.
      names(
        arrange(
          files.map((one) => ({ ...one, place: '' })),
          look({ group: 'place', ...extra }),
        )[0]!.entries,
      )

    expect(flat({ sort: 'size' })).toEqual([
      'notes.txt',
      'Cover.png',
      'take 10.mp4',
      'take 2.mp4',
      'mix.wav',
    ])
    expect(flat({ sort: 'size', descending: true })[0]).toBe('mix.wav')
    // A file whose time is not known stands last, whichever way the rest go.
    expect(flat({ sort: 'modified' })).toEqual([
      'notes.txt',
      'take 2.mp4',
      'Cover.png',
      'take 10.mp4',
      'mix.wav',
    ])
    expect(flat({ sort: 'modified', descending: true })).toEqual([
      'take 10.mp4',
      'Cover.png',
      'take 2.mp4',
      'notes.txt',
      'mix.wav',
    ])
    expect(flat({ sort: 'category' })).toEqual([
      'Cover.png',
      'mix.wav',
      'take 2.mp4',
      'take 10.mp4',
      'notes.txt',
    ])
    expect(flat({ sort: 'name', descending: true })[0]).toBe('take 10.mp4')
  })
})

describe('the look', () => {
  const store = (held: Record<string, string> = {}) => ({
    getItem: (key: string) => held[key] ?? null,
    setItem: (key: string, value: string) => {
      held[key] = value
    },
  })

  it('is kept and read back', () => {
    const held = store()
    const mine = look({
      view: 'table',
      group: 'place',
      sort: 'size',
      descending: true,
      only: ['video'],
    })
    saveLook(mine, held, true)
    expect(loadLook(held)).toEqual(mine)
  })

  it("opens in the space's view until the person chooses one here (v0.191)", () => {
    const held = store()
    saveLook(look({ view: 'tiles', sort: 'size' }), held)
    expect(loadLook(held, 'list')).toMatchObject({ view: 'list', sort: 'size' })
    saveLook(look({ view: 'table', sort: 'size' }), held, true)
    expect(loadLook(held, 'list').view).toBe('table')
  })

  it('keeps a view chosen before the space had one', () => {
    const before = store({ 'kilna.files.look': JSON.stringify({ view: 'large' }) })
    expect(loadLook(before, 'list').view).toBe('large')
    // The old default was never a choice: the space's view stands.
    const untouched = store({ 'kilna.files.look': JSON.stringify({ view: 'tiles' }) })
    expect(loadLook(untouched, 'list').view).toBe('list')
  })

  it('falls back to the default for anything it cannot read', () => {
    expect(loadLook(store())).toEqual(DEFAULT_LOOK)
    expect(loadLook(store({ 'kilna.files.look': 'not json' }))).toEqual(DEFAULT_LOOK)
    expect(
      loadLook(
        store({
          'kilna.files.look': JSON.stringify({
            view: 'carousel',
            sort: 7,
            only: ['video', 'spam'],
          }),
        }),
      ),
    ).toEqual({ ...DEFAULT_LOOK, only: ['video'] })
  })
})

describe('looking at a file', () => {
  it('shows what the window can draw, and says what is known of the rest', () => {
    for (const [name, sight] of [
      ['cover.png', 'image'],
      ['logo.svg', 'image'],
      ['take.mp4', 'video'],
      // Filed as a clip by its ending, and not one the window plays.
      ['old.avi', 'other'],
      ['mix.wav', 'sound'],
      ['lyrics.txt', 'text'],
      ['subs.srt', 'text'],
      ['notes.md', 'text'],
      ['data.json', 'text'],
      ['brief.pdf', 'pdf'],
      ['stems.zip', 'other'],
      ['brief.docx', 'other'],
    ] as const) {
      expect(sightOf(entry(name)), name).toBe(sight)
    }
  })

  it('asks the system to open only what the backend will: never a program', () => {
    const opens = (name: string) => opensInSystem(entry(name))
    expect(['a.png', 'a.mp4', 'a.wav', 'a.pdf', 'a.txt', 'a.md'].every(opens)).toBe(true)
    expect(['a.exe', 'a.zip', 'a.srt', 'a.bat', 'a'].some(opens)).toBe(false)
  })

  it('pages through the files that are looked at, going round at either end', () => {
    const files = [entry('a.png'), entry('mix.wav'), entry('b.mp4'), entry('c.txt')]
    // A sound is heard, not looked at: the arrows step over it.
    expect(neighbour(files, 'a.png', 1)?.name).toBe('b.mp4')
    expect(neighbour(files, 'c.txt', 1)?.name).toBe('a.png')
    expect(neighbour(files, 'a.png', -1)?.name).toBe('c.txt')
    // Alone, or not among them, there is nowhere to go.
    expect(neighbour([entry('a.png'), entry('mix.wav')], 'a.png', 1)).toBeUndefined()
    expect(neighbour(files, 'gone.png', 1)).toBeUndefined()
    // A file that is not there is not looked at either.
    const gap = [entry('a.png'), entry('lost.png', { missing: true }), entry('b.png')]
    expect(neighbour(gap, 'a.png', 1)?.name).toBe('b.png')
  })
})

/*
 * Two lists the window keeps beside the backend's: what is read as text, and
 * what the system may be asked to open. The backend is the one that refuses
 * (`folder::TEXTS`, `folder::OPENABLE`); the window only decides what to offer,
 * and an offer the backend then refuses is a broken button. Mirrored by hand
 * since v0.122 - held together here, by reading the Rust (wish 8081 p.8).
 */
describe('a path under a folder', () => {
  it('is read with either slash and either case, and the folder is its own', () => {
    expect(liesUnder('D:\\Media\\songs\\a.wav', 'd:/media')).toBe(true)
    expect(liesUnder('D:/Media', 'D:/Media/')).toBe(true)
    expect(liesUnder('D:/Media-old/a.wav', 'D:/Media')).toBe(false)
    expect(liesUnder('D:/Media/a.wav', '')).toBe(false)
  })
})

describe('the lists the window mirrors from the backend', () => {
  const rust = readFileSync(new URL('../../src-tauri/src/folder.rs', import.meta.url), 'utf8')
  const listOf = (name: string): string[] => {
    const found = new RegExp(String.raw`pub const ${name}: &\[&str\] = &\[([^\]]*)\]`).exec(rust)
    expect(found, `folder::${name} is in folder.rs`).not.toBeNull()
    return [...found![1]!.matchAll(/"([^"]+)"/g)].map((match) => match[1]!)
  }

  it('reads as text what the backend reads', () => {
    expect([...TEXTS].sort()).toEqual(listOf('TEXTS').sort())
  })

  it('offers to open what the backend opens', () => {
    expect([...OPENABLE].sort()).toEqual(listOf('OPENABLE').sort())
  })
})
