import type { Asset, SceneFrame } from '@/lib/api/types'
import { assetName, categoryOf, type FileEntry } from '@/lib/fileList'
import { extensionOf, nameOf } from '@/lib/media'

/*
 * A file as it is looked at (v0.247): what a thumbnail and the viewer need to
 * know of one, wherever it comes from - a work's file, a picture of a card of
 * the canon, a reference of a style, a frame of a scene. An entry of the
 * Files tab is one as it stands; the rest are made here.
 */
export type Shown = Pick<FileEntry, 'key' | 'name' | 'path' | 'ending' | 'category'> &
  Partial<Pick<FileEntry, 'size' | 'modified' | 'missing' | 'cloud' | 'preview' | 'transfer'>>

/** A file by its path alone, under the name it is called on screen. */
export function shownPath(path: string, name = nameOf(path), key = path): Shown {
  // A copy the space keeps may be stored under a name with no ending: then
  // the name it arrived under says what it is.
  const read = extensionOf(path) === '' ? name : path
  return { key, name, path, ending: extensionOf(read), category: categoryOf(read) }
}

/** An attached file. */
export function shownAsset(asset: Asset): Shown {
  const read = extensionOf(asset.path) === '' ? (asset.original_name ?? asset.path) : asset.path
  return {
    ...shownPath(asset.path, assetName(asset), asset.id),
    ending: extensionOf(read),
    category: categoryOf(read),
    size: asset.size_bytes,
  }
}

/** A still or a clip of a scene. */
export function shownFrame(frame: SceneFrame): Shown {
  return shownPath(frame.path, frame.original_name ?? nameOf(frame.path), frame.id)
}
