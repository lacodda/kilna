import { fileSrc } from '@/lib/api/assets'
import { cloudPicturesFirst, cloudSend } from '@/lib/api/cloud'
import type {
  CloudAsked,
  CloudMark,
  CloudPreview,
  ProfileConfig,
  Transfer,
  WorkCloud,
} from '@/lib/api/types'
import { categoryOf, type FileEntry } from '@/lib/fileList'
import { extensionOf, mediaKindOf } from '@/lib/media'

/*
 * A work's files and the space's cloud, as the Files tab draws them (v0.193,
 * ADR 0113): what the cloud holds of each file, what is on its way up or
 * back, and the files whose places on the disk were freed - drawn where they
 * were, by the picture kept of them, with the way to bring them back. Since
 * v0.221 (ADR 0122) a file only the cloud holds that kilna never freed is
 * drawn by the picture its cloud keeps, asked for while it is on the screen.
 */

/** The longest side of the picture kept of a file whose place is freed. */
const PREVIEW_SIDE = 400

/** How long a picture is waited for before the file is freed without one. */
const PATIENCE = 15_000

/** How many pictures are drawn at once when many files are freed together
 *  (v0.201): every clip opened decodes a frame, and forty at once stall the
 *  window. */
const DRAWN_TOGETHER = 4

/** A path as one place: the same file however its separators run, and in
 *  any case on Windows, whose disks do not tell `A` from `a`. */
export function placeKey(path: string): string {
  const forward = path.replaceAll('\\', '/')
  return /^[a-zA-Z]:\//.test(forward) ? forward.toLowerCase() : forward
}

/** Whether a file is only in the cloud: its place on the disk is free. */
export function isGhost(entry: Pick<FileEntry, 'cloud'>): boolean {
  return entry.cloud === 'onlyThere'
}

/** The key a file only the cloud holds is drawn under while no entry of the
 *  work's stands for it. */
export function ghostKeyOf(path: string): string {
  return `cloud:${placeKey(path)}`
}

/** Whether the cloud may keep a picture of a file: a picture or a video
 *  (v0.221). A sound or a text has none, and is drawn by its kind. */
export function mayHavePicture(entry: Pick<FileEntry, 'category'>): boolean {
  return entry.category === 'image' || entry.category === 'video'
}

/** How long the files that came onto the screen together are gathered
 *  before the cloud is asked about them in one call. */
const GATHER = 150

const wantedFirst = new Set<string>()
let asking: ReturnType<typeof setTimeout> | undefined

/** Ask the cloud first for the small picture of the file at `path`, with the
 *  others that came onto the screen with it (v0.221). The background asks
 *  for every picture anyway: a failure here only loses the order. */
function wantPicture(path: string): void {
  wantedFirst.add(path)
  if (asking !== undefined) return
  asking = setTimeout(() => {
    asking = undefined
    const paths = [...wantedFirst]
    wantedFirst.clear()
    cloudPicturesFirst(paths).catch(() => undefined)
  }, GATHER)
}

let watcher: IntersectionObserver | undefined
const watched = new Map<Element, string>()

/** Stop watching a tile: once nothing is watched, the watcher goes too, so
 *  a tab closed leaves none behind. */
function unwatch(element: Element) {
  if (!watched.delete(element)) return
  watcher?.unobserve(element)
  if (watched.size === 0) {
    watcher?.disconnect()
    watcher = undefined
  }
}

/**
 * Watch a tile still without its picture, and ask for the picture first once
 * the tile comes onto the screen (v0.221): a channel's archive is thousands
 * of files, and the ones looked at should not wait behind the rest. One
 * watcher for every tile. Answers how to stop watching.
 */
export function watchForPicture(element: Element, path: string): () => void {
  if (typeof IntersectionObserver === 'undefined') {
    wantPicture(path)
    return () => undefined
  }
  watcher ??= new IntersectionObserver((seen) => {
    for (const one of seen) {
      if (!one.isIntersecting) continue
      const shown = watched.get(one.target)
      if (shown !== undefined) wantPicture(shown)
      unwatch(one.target)
    }
  })
  watched.set(element, path)
  watcher.observe(element)
  return () => unwatch(element)
}

/** Whether a space is placed in a cloud: a plugin to carry its files and
 *  a folder of the cloud's to keep them in - as the backend's
 *  `CloudConfig::place` says. */
export function cloudPlaced(config: ProfileConfig): boolean {
  const cloud = config.files?.cloud
  const plugin = (cloud?.plugin ?? '').trim()
  const folder = (cloud?.folder ?? '').replaceAll('\\', '/').split('/')
  return plugin !== '' && folder.some((step) => step.trim() !== '')
}

/** Whether a transfer is still to happen or happening. */
export function isPending(transfer: Transfer | undefined): boolean {
  return transfer !== undefined && transfer.state !== 'failed'
}

/**
 * A work's files with what the cloud holds of them, and the files only the
 * cloud holds now among them, where they were.
 *
 * A file attached to the work whose place was freed is not missing: its
 * record names a file in the cloud, and it is drawn as one, not as a file
 * to look for.
 */
export function withCloud(
  entries: readonly FileEntry[],
  cloud: WorkCloud | undefined,
  transfers: readonly Transfer[] | undefined,
): FileEntry[] {
  const marks = new Map<string, CloudMark>()
  for (const mark of cloud?.marks ?? []) marks.set(placeKey(mark.path), mark)
  const going = new Map<string, Transfer>()
  for (const transfer of transfers ?? []) {
    if (transfer.path !== undefined) going.set(placeKey(transfer.path), transfer)
  }
  const drawn = new Set<string>()
  const marked = entries.map((entry): FileEntry => {
    const key = placeKey(entry.path)
    const mark = marks.get(key)
    const transfer = going.get(key)
    if (mark === undefined && transfer === undefined) return entry
    drawn.add(key)
    const ghost = mark?.standing === 'onlyThere'
    return {
      ...entry,
      cloud: mark?.standing,
      preview: mark?.preview,
      transfer,
      missing: ghost ? undefined : entry.missing,
    }
  })
  for (const mark of cloud?.marks ?? []) {
    const key = placeKey(mark.path)
    if (mark.standing !== 'onlyThere' || drawn.has(key)) continue
    marked.push(ghostOf(mark, going.get(key)))
  }
  return marked
}

/** A file only the cloud holds, as an entry of the work's folder. */
function ghostOf(mark: CloudMark, transfer: Transfer | undefined): FileEntry {
  const cut = mark.relative.lastIndexOf('/')
  const name = mark.relative.slice(cut + 1)
  return {
    key: ghostKeyOf(mark.path),
    name,
    path: mark.path,
    ending: extensionOf(name),
    category: categoryOf(name),
    place: cut === -1 ? '' : mark.relative.slice(0, cut),
    roles: [],
    size: mark.size,
    lies: 'folder',
    relative: mark.relative,
    cloud: 'onlyThere',
    preview: mark.preview,
    transfer,
  }
}

/**
 * The picture a file is kept by once its place is freed: the picture
 * itself, or a frame a second into the clip, its longest side
 * `PREVIEW_SIDE`, as JPEG. Nothing for a sound or a file the window cannot
 * draw - such a file is freed all the same, and drawn by its kind.
 *
 * The window draws it because kilna's core reads no picture and no clip
 * (no ffmpeg in the core, 2026-09-11). It can: the asset protocol answers
 * the window's origin, so a frame drawn on a canvas may be read back.
 */
async function previewOf(path: string): Promise<CloudPreview | null> {
  const kind = mediaKindOf(path)
  if (kind !== 'picture' && kind !== 'clip') return null
  try {
    const bytes = await within(kind === 'picture' ? fromPicture(path) : fromClip(path))
    return bytes === null ? null : { path, bytes: Array.from(bytes) }
  } catch {
    return null
  }
}

function within<T>(work: Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('the picture took too long')), PATIENCE)
    work.then(
      (value) => {
        clearTimeout(timer)
        resolve(value)
      },
      (cause: unknown) => {
        clearTimeout(timer)
        reject(cause instanceof Error ? cause : new Error(String(cause)))
      },
    )
  })
}

async function fromPicture(path: string): Promise<Uint8Array | null> {
  const image = await new Promise<HTMLImageElement>((resolve, reject) => {
    const loaded = new Image()
    loaded.crossOrigin = 'anonymous'
    loaded.onload = () => resolve(loaded)
    loaded.onerror = () => reject(new Error('the picture could not be read'))
    loaded.src = fileSrc(path)
  })
  return drawn(image, image.naturalWidth, image.naturalHeight)
}

async function fromClip(path: string): Promise<Uint8Array | null> {
  const video = document.createElement('video')
  try {
    await new Promise<void>((resolve, reject) => {
      video.crossOrigin = 'anonymous'
      video.muted = true
      video.preload = 'auto'
      // A second in, or a tenth of a shorter clip: past a fade from black.
      video.onloadedmetadata = () => {
        video.currentTime = Math.min(1, (Number.isFinite(video.duration) ? video.duration : 0) / 10)
      }
      video.onseeked = () => resolve()
      video.onerror = () => reject(new Error('the clip could not be read'))
      video.src = fileSrc(path)
    })
    return await drawn(video, video.videoWidth, video.videoHeight)
  } finally {
    // Let go of the clip, which the window would otherwise keep reading.
    video.removeAttribute('src')
    video.load()
  }
}

async function drawn(
  source: CanvasImageSource,
  wide: number,
  tall: number,
): Promise<Uint8Array | null> {
  if (wide === 0 || tall === 0) return null
  const scale = Math.min(1, PREVIEW_SIDE / Math.max(wide, tall))
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(wide * scale))
  canvas.height = Math.max(1, Math.round(tall * scale))
  const context = canvas.getContext('2d')
  if (context === null) return null
  context.drawImage(source, 0, 0, canvas.width, canvas.height)
  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, 'image/jpeg', 0.82),
  )
  return blob === null ? null : new Uint8Array(await blob.arrayBuffer())
}

/** The pictures of many files, drawn a few at a time (v0.201); a file the
 *  window cannot draw has none. */
export async function previewsOf(paths: readonly string[]): Promise<CloudPreview[]> {
  const drawn: CloudPreview[] = []
  let next = 0
  const draw = async () => {
    for (let path = paths[next++]; path !== undefined; path = paths[next++]) {
      const preview = await previewOf(path)
      if (preview !== null) drawn.push(preview)
    }
  }
  await Promise.all(Array.from({ length: Math.min(DRAWN_TOGETHER, paths.length) }, draw))
  return drawn
}

/** Send files to the cloud and free their places once they are there, each
 *  with the picture it is drawn by from then on (v0.201): what a selection
 *  and the space's rules free. */
export async function freeFiles(paths: readonly string[], language: string): Promise<CloudAsked> {
  const previews = await previewsOf(paths)
  return cloudSend({ paths: [...paths], free: true, previews, language })
}
