import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import type { Asset, NewAsset, Twin } from '@/lib/api/types'
import { bytesOf } from '@/lib/compose'

// Files kept in the workspace, and the covers among them.

/** The event said when a thing's folder in the space's files followed its
 *  new name (v0.258, ADR 0153): the paths of its files changed. */
export const MEDIA_MOVED = 'media:moved'

/** Bring a file in. `twin` is what the person chose for a file the space
 *  already has, when the space asked (v0.191). */
export const attachAsset = (source: string, asset: NewAsset, twin?: Twin) =>
  invoke<Asset>('attach_asset', { source, asset, twin: twin ?? null })
export const listWorkAssets = (workId: string) => invoke<Asset[]>('list_work_assets', { workId })
/** The files attached to one release - its thumbnail, its subtitles - oldest first. */
export const listReleaseAssets = (releaseId: string) =>
  invoke<Asset[]>('list_release_assets', { releaseId })
/** The cover of every work that has one, as [work id, path] pairs. */
export const listCovers = () => invoke<[string, string][]>('list_covers')
export const detachAsset = (id: string) => invoke<void>('detach_asset', { id })
/** A picture pasted straight onto a work - a candidate for its cover. */
export const pasteAsset = (bytes: Uint8Array, name: string, asset: NewAsset, twin?: Twin) =>
  invoke<Asset>('paste_asset', { bytes: Array.from(bytes), name, asset, twin: twin ?? null })
/** Call a file kept in the space's own `media/` something else, or `null` to
 *  go back to the name it arrived under. Recorded, so an undo takes it back.
 *  A file anywhere else is renamed on disk: `renameWorkFile`. */
export const renameAsset = (id: string, label: string | null) =>
  invoke<Asset>('rename_asset', { id, label })
/** Move a file kept in the workspace's own `media/` into its work's folder on
 *  disk - the other way from copying a folder's file into the workspace. It
 *  stays attached, and is the person's file from then on. */
export const moveAssetToFolder = (id: string) => invoke<Asset>('move_asset_to_folder', { id })
/** Make a picture the work's cover: the final one, the release's preview. */
export const chooseCover = (id: string) => invoke<Asset>('choose_cover', { id })
/** Make a picture lying in its work's folder the cover - recorded where it
 *  lies, never copied. */
export const chooseCoverFile = (workId: string, path: string) =>
  invoke<Asset>('choose_cover_file', { workId, path })
/** Record pictures of a work's folder as candidates for its cover, where
 *  they lie (v0.201); answers how many. One undo lets them go. */
export const markCandidates = (workId: string, paths: string[]) =>
  invoke<number>('mark_candidates', { workId, paths })
/** Point a record whose file went missing at the file it is now. */
export const relinkAsset = (id: string, path: string) => invoke<Asset>('relink_asset', { id, path })
/**
 * A file's bytes, for the window to draw on without tainting a canvas.
 *
 * The backend answers with raw bytes, which arrive as an `ArrayBuffer` over
 * the IPC protocol and as an array of numbers over the message channel the
 * window falls back to - measured on the owner's machine: a Blob made of the
 * array was the text "137,80,78,..." and no picture. Both are taken.
 */
export async function assetBytes(id: string): Promise<ArrayBuffer> {
  return bytesOf(await invoke<ArrayBuffer | number[]>('asset_bytes', { id }))
}
/** Write a picture the window composed to a place the person chose. */
export const savePicture = (path: string, bytes: Uint8Array) =>
  invoke<void>('save_picture', { path, bytes: Array.from(bytes) })
/** A file in the workspace, as a URL the window may fetch.

    A path on disk is not one: the webview reaches a local file through the
    asset protocol, whose scope is granted at startup for the workspace's own
    files directory and nothing else. */
export const fileSrc = (path: string) => convertFileSrc(path)

/**
 * A picture drawn small, by a URL the window may fetch: its small copy,
 * made once and kept in the machine's cache (v0.259, ADR 0154), so that a
 * tile does not hold a cover of four thousand pixels to show it at sixty.
 * `across` is the shorter side the picture is drawn at, at most, in CSS
 * pixels - for a box it fills (`cover`), the box's longer side. A file no
 * small copy is made of, an animation or a picture already as small, comes
 * as it is. Only for drawing: what reads the pixels, or opens the picture
 * large, takes `fileSrc`.
 */
export function thumbSrc(path: string, across: number): string {
  const side = Math.ceil(across * (globalThis.devicePixelRatio || 1))
  return `${convertFileSrc(path, 'thumb')}?side=${side}`
}
