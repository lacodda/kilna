import type { Asset, CloudStanding, Lies, Transfer, WorkFile } from '@/lib/api/types'
import { extensionOf } from '@/lib/media'
import { fromSpace, keepInSpace } from '@/lib/spaceStore'

/*
 * A work's files as a list a person can look through (FR-14, v0.121): what
 * each file is, where it lies, and the ways the Files tab arranges them.
 *
 * Two kinds of file meet here - one copied into the workspace and attached to
 * the work, one found in the work's folder on disk - and both are drawn the
 * same way, so they are one shape: an entry. What tells them apart is where
 * they lie (`place`), not how they look. Since v0.189 they are one list as
 * well, read whole from the backend (`work_files`): a file attached in the
 * folder stands where it lies, with its role on it.
 *
 * Until v0.121 the tab drew tiles and nothing else, grouped by what a file was
 * for. That was right for three pictures and wrong for a folder of renders:
 * forty takes are found by their date or their size, in a list, not by
 * looking at forty thumbnails of the same shot.
 */

/** What a file is, by its ending: the four a person sorts files into. */
export const CATEGORIES = ['image', 'audio', 'video', 'other'] as const
export type FileCategory = (typeof CATEGORIES)[number]

const IMAGES = ['png', 'jpg', 'jpeg', 'webp', 'gif', 'avif', 'svg', 'bmp']
const AUDIO = ['mp3', 'wav', 'flac', 'm4a', 'aac', 'ogg', 'oga', 'opus']
const VIDEO = ['mp4', 'webm', 'mov', 'm4v', 'mkv', 'avi']

/** The category of a path: everything that is not a picture, a sound or a
 *  clip - a text, subtitles, a PDF, an archive - is "other". */
export function categoryOf(path: string): FileCategory {
  const ending = extensionOf(path)
  if (IMAGES.includes(ending)) return 'image'
  if (AUDIO.includes(ending)) return 'audio'
  if (VIDEO.includes(ending)) return 'video'
  return 'other'
}

/** What a file is to its work, beyond being one of its files. */
export type FileRole = 'cover' | 'candidate' | 'finished' | 'frame' | 'clip'

/** One file, as the tab draws it. */
export interface FileEntry {
  /** Unique among the entries drawn together. */
  key: string
  /** What it is called on screen: a file of the space's `media/` by what
   *  the person named it or the name it arrived under; any other by its
   *  name on disk. */
  name: string
  path: string
  /** The file's own ending, lowercase - read off the file, not off what it
   *  is called: a file renamed "Final take" is still a `wav`. */
  ending: string
  category: FileCategory
  /** The group it stands in gathered by place: the folder inside the work's
   *  own it is in, `''` for the work's folder itself, or `MEDIA_PLACE` and
   *  `ELSEWHERE_PLACE` for a file lying outside it. */
  place: string
  roles: FileRole[]
  size: number
  /** When it last changed, as RFC 3339, when the system says. */
  modified?: string
  /** Where it lies: in the work's folder, among the space's own copies, or
   *  anywhere else. */
  lies: Lies
  /** Where it is inside the work's folder, `/` between the steps. */
  relative?: string
  /** Its record names a file that is not there (v0.189). */
  missing?: boolean
  /** What kilna records of it, when anything. */
  asset?: Asset
  /** The number of the scene a still or a clip is material of. */
  scene?: number
  /** Its other names inside the work's folder: hard links of one file. */
  also?: string[]
  /** How it stands with the space's cloud (v0.193): up, changed since it
   *  went, or only there - its place on the disk freed. */
  cloud?: CloudStanding
  /** For a file only in the cloud, the picture kept of it. */
  preview?: string
  /** On its way to the cloud or back, or failed to go. */
  transfer?: Transfer
}

/** The group of the files kept among the space's own copies - a name no
 *  folder on disk can have, since no file name holds a colon. */
export const MEDIA_PLACE = ':media'
/** The group of the files named where they lay, outside the work's folder. */
export const ELSEWHERE_PLACE = ':elsewhere'

/** What an attached file is called on screen: the person's name for it
 *  (v0.172), or the name it arrived under. */
export function assetName(asset: Pick<Asset, 'id' | 'label' | 'original_name'>): string {
  return asset.label ?? asset.original_name ?? asset.id
}

/** A file of the work's one list as an entry. A copy kilna keeps is read by
 *  the name it arrived under - the name it is stored as is the workspace's
 *  own, and may have no ending; any other file by its name on disk. */
export function entryOfWorkFile(file: WorkFile): FileEntry {
  const read = file.lies === 'media' ? (file.asset?.original_name ?? file.path) : file.path
  const relative = file.relative ?? ''
  const cut = relative.lastIndexOf('/')
  return {
    key: file.key,
    name: file.name,
    path: file.path,
    ending: extensionOf(read),
    category: categoryOf(read),
    place:
      file.lies === 'folder'
        ? cut === -1
          ? ''
          : relative.slice(0, cut)
        : file.lies === 'media'
          ? MEDIA_PLACE
          : ELSEWHERE_PLACE,
    roles: file.roles,
    size: file.size,
    modified: file.modified,
    lies: file.lies,
    relative: file.relative,
    missing: file.missing,
    asset: file.asset,
    scene: file.scene,
    also: file.also,
  }
}

/** How the files are drawn: the four ways a file manager offers. */
export const VIEWS = ['large', 'tiles', 'list', 'table'] as const
export type FileView = (typeof VIEWS)[number]

/** What the files are gathered by: what they are, or where they lie. */
export type GroupBy = 'type' | 'place'

export const SORTS = ['name', 'modified', 'size', 'category'] as const
export type SortBy = (typeof SORTS)[number]

/** How a person has the Files tab arranged. Theirs, not the work's: kept on
 *  this machine and the same on every card. */
export interface FilesLook {
  view: FileView
  group: GroupBy
  sort: SortBy
  descending: boolean
  /** The categories shown; none ticked means all of them. */
  only: FileCategory[]
}

export const DEFAULT_LOOK: FilesLook = {
  view: 'tiles',
  group: 'type',
  sort: 'name',
  descending: false,
  only: [],
}

const STORED = 'kilna.files.look'
/** The view, kept apart (v0.191): only once the person has chosen one does
 *  it stand over the space's own. */
const VIEW_STORED = 'kilna.files.view'

/** The look kept on this machine, with anything unreadable put back to the
 *  default - a key from an older release, a hand edit. The view is the one
 *  the person chose here, else the space's (`spaceView`, v0.191). */
export function loadLook(
  storage: Pick<Storage, 'getItem'> = localStorage,
  spaceView: FileView = DEFAULT_LOOK.view,
): FilesLook {
  let kept: Kept = {}
  try {
    const raw = storage.getItem(STORED)
    const read: unknown = raw === null ? {} : JSON.parse(raw)
    if (typeof read === 'object' && read !== null) kept = read as typeof kept
  } catch {
    // Not JSON: the default.
  }
  return lookFrom(kept, chosenView(storage, kept.view), spaceView)
}

type Kept = Partial<Record<keyof FilesLook, unknown>>

/** A look read from what was kept, anything unreadable put back. */
function lookFrom(kept: Kept, view: unknown, spaceView: FileView): FilesLook {
  const oneOf = <T extends string>(all: readonly T[], value: unknown, otherwise: T): T =>
    all.includes(value as T) ? (value as T) : otherwise
  return {
    view: oneOf(VIEWS, view, spaceView),
    group: oneOf(['type', 'place'] as const, kept.group, DEFAULT_LOOK.group),
    sort: oneOf(SORTS, kept.sort, DEFAULT_LOOK.sort),
    descending: kept.descending === true,
    only: Array.isArray(kept.only)
      ? CATEGORIES.filter((category) => (kept.only as unknown[]).includes(category))
      : [],
  }
}

const isKept = (value: unknown): value is Kept => typeof value === 'object' && value !== null

/**
 * The look the last work of `kind` in the space was arranged in (v0.196): a
 * video's files read as a table and a song's as tiles, and the next one of
 * each opens so. Over the machine's look, which is what a kind not arranged
 * yet opens in.
 */
export function kindLook(kind: string, spaceView: FileView): FilesLook | undefined {
  const kept = fromSpace(`files.look.${kind}`, isKept)
  return kept === undefined ? undefined : lookFrom(kept, kept.view, spaceView)
}

/** Keeps how a work of `kind` is arranged, for the next one. */
export function keepKindLook(kind: string, look: FilesLook): void {
  keepInSpace(`files.look.${kind}`, look)
}

/** The view the person chose on this machine, if they chose one. Before
 *  v0.191 it travelled with the rest of the look: a view other than the old
 *  default there was a choice, and still is. */
function chosenView(storage: Pick<Storage, 'getItem'>, before: unknown): unknown {
  const kept = storage.getItem(VIEW_STORED)
  if (kept !== null) return kept
  return before === DEFAULT_LOOK.view ? null : before
}

/** Keep the look on this machine; the view only when the person chose it
 *  (`viewChosen`), so the space's view stands until they do. */
export function saveLook(
  look: FilesLook,
  storage: Pick<Storage, 'setItem'> = localStorage,
  viewChosen = false,
): void {
  try {
    const { view, ...rest } = look
    storage.setItem(STORED, JSON.stringify(rest))
    if (viewChosen) storage.setItem(VIEW_STORED, view)
  } catch {
    // A full or closed store: the look holds for this sitting.
  }
}

/** Files gathered under one heading. */
export interface FileGroup {
  /** A category, or a place. */
  key: string
  by: GroupBy
  entries: FileEntry[]
}

/**
 * The entries as the look arranges them: narrowed to the ticked categories,
 * gathered by type or by place, each group sorted.
 *
 * By type the groups stand in the order of `CATEGORIES`. By place they stand
 * in `places` when it is given, and otherwise with the work's own folder
 * first, the folders under it by name, and the files lying outside it last -
 * the space's own copies, then the rest. A group with nothing in it is not
 * there at all: an empty heading is furniture.
 */
export function arrange(
  entries: readonly FileEntry[],
  look: FilesLook,
  places?: readonly string[],
): FileGroup[] {
  const shown =
    look.only.length === 0 ? entries : entries.filter((one) => look.only.includes(one.category))
  const gathered = new Map<string, FileEntry[]>()
  for (const entry of shown) {
    const key = look.group === 'type' ? entry.category : entry.place
    const group = gathered.get(key)
    if (group) group.push(entry)
    else gathered.set(key, [entry])
  }

  const order: string[] =
    look.group === 'type'
      ? [...CATEGORIES]
      : places !== undefined
        ? [...places]
        : [...gathered.keys()].sort(
            (a, b) =>
              placeRank(a) - placeRank(b) || a.localeCompare(b, undefined, { numeric: true }),
          )
  // A place nobody named an order for still shows, after the rest.
  for (const key of gathered.keys()) if (!order.includes(key)) order.push(key)

  return order.flatMap((key) => {
    const group = gathered.get(key)
    return group === undefined
      ? []
      : [{ key, by: look.group, entries: sorted(group, look.sort, look.descending) }]
  })
}

/** Where a place stands among the groups: the work's folder, its folders,
 *  the space's copies, anywhere else. */
function placeRank(place: string): number {
  if (place === '') return 0
  if (place === MEDIA_PLACE) return 2
  if (place === ELSEWHERE_PLACE) return 3
  return 1
}

/** By name the way a person reads names - `take 2` before `take 10`. */
const byName = (a: FileEntry, b: FileEntry) =>
  a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' })

function sorted(entries: FileEntry[], sort: SortBy, descending: boolean): FileEntry[] {
  const compare = (a: FileEntry, b: FileEntry): number => {
    switch (sort) {
      case 'name':
        return byName(a, b)
      case 'size':
        return a.size - b.size || byName(a, b)
      case 'category':
        return (
          CATEGORIES.indexOf(a.category) - CATEGORIES.indexOf(b.category) ||
          a.ending.localeCompare(b.ending) ||
          byName(a, b)
        )
      case 'modified': {
        // A file whose time is not known stands last either way: it is not
        // older than the rest, it is unknown.
        if (a.modified === undefined || b.modified === undefined) {
          return a.modified === b.modified ? byName(a, b) : a.modified === undefined ? 1 : -1
        }
        return a.modified.localeCompare(b.modified) || byName(a, b)
      }
    }
  }
  const unknownLast = (a: FileEntry, b: FileEntry) =>
    sort === 'modified' && (a.modified === undefined) !== (b.modified === undefined)
  return [...entries].sort((a, b) => {
    const order = compare(a, b)
    return descending && !unknownLast(a, b) ? -order : order
  })
}

/** What looking at a file inside kilna shows (FR-14): the picture, the
 *  clip, the text, the document - or, for anything else, what is known of
 *  it. A sound is not looked at: it plays in the card's player. */
export type Sight = 'image' | 'video' | 'text' | 'pdf' | 'sound' | 'other'

/** The endings read inside the window as text - the list the backend holds
 *  the reading to (`folder::TEXTS`). */
export const TEXTS = ['txt', 'md', 'srt', 'vtt', 'lrc', 'json', 'csv', 'log', 'yaml', 'yml']

/** What the window itself can draw of the pictures and clips: a file filed
 *  as one by its ending and not among these is shown as what is known. */
const DRAWN = [
  'png',
  'jpg',
  'jpeg',
  'webp',
  'gif',
  'avif',
  'svg',
  'bmp',
  'mp4',
  'webm',
  'mov',
  'm4v',
]

export function sightOf({ ending, category }: Pick<FileEntry, 'ending' | 'category'>): Sight {
  if (category === 'audio') return 'sound'
  if (category === 'image') return DRAWN.includes(ending) ? 'image' : 'other'
  if (category === 'video') return DRAWN.includes(ending) ? 'video' : 'other'
  if (ending === 'pdf') return 'pdf'
  return TEXTS.includes(ending) ? 'text' : 'other'
}

/** The endings the system may be asked to open a file of: what the backend
 *  will open (`folder::OPENABLE`) - a picture, a clip, a sound, a plain
 *  document, never a program. */
export const OPENABLE = [
  ...['png', 'jpg', 'jpeg', 'webp', 'gif', 'avif'],
  ...['mp4', 'webm', 'mov', 'm4v'],
  ...['mp3', 'wav', 'flac', 'm4a', 'aac', 'ogg', 'oga', 'opus'],
  ...['pdf', 'txt', 'md'],
]

export function opensInSystem({ ending }: Pick<FileEntry, 'ending'>): boolean {
  return OPENABLE.includes(ending)
}

type Looked = Pick<FileEntry, 'key' | 'ending' | 'category' | 'missing'>

/** The entries that are looked at, the ones the viewer pages through: not a
 *  sound, which is heard, and not a file that is not there. */
export function lookedAt<T extends Looked>(entries: readonly T[]): T[] {
  return entries.filter((one) => sightOf(one) !== 'sound' && one.missing !== true)
}

/** The entry `step` places from `key` among those that are looked at - the
 *  sounds and the files that are not there left out - going round at either
 *  end. */
export function neighbour<T extends Looked>(
  entries: readonly T[],
  key: string,
  step: 1 | -1,
): T | undefined {
  const seen = lookedAt(entries)
  const at = seen.findIndex((one) => one.key === key)
  if (at === -1 || seen.length < 2) return undefined
  return seen[(at + step + seen.length) % seen.length]
}

/** Whether `path` lies under the folder `root`, the folder itself included.
 *  Read the way the systems a person keeps a media folder on read paths:
 *  either slash, and letters in either case. Only for what to offer - the
 *  backend decides what is done. */
export function liesUnder(path: string, root: string): boolean {
  const plain = (one: string) => one.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()
  const at = plain(path)
  const under = plain(root)
  return under !== '' && (at === under || at.startsWith(`${under}/`))
}
