import { invoke } from '@tauri-apps/api/core'
import type {
  CloudAsked,
  CloudSend,
  CloudStatus,
  FileStorage,
  OutsideWorks,
  Stock,
  StorageOffer,
  Transfer,
  WorkCloud,
} from '@/lib/api/types'

// A space's files in its cloud (v0.193, ADR 0113): sent up through the
// storage plugin the space names, their places freed once they are there,
// brought back on asking. Transfers wait in the space's queue and go one at
// a time; the backend says each change on `cloud:changed`, and how far the
// file in hand is on `cloud:progress`.

/** The event said whenever a transfer is asked for, begins, ends or fails. */
export const CLOUD_CHANGED = 'cloud:changed'
/** The event said as the file in hand moves. */
export const CLOUD_PROGRESS = 'cloud:progress'
/** The event said when the cloud gave the small picture of a file only it
 *  holds (v0.221): the tile draws it. */
export const CLOUD_PICTURED = 'cloud:pictured'

/** How far the file in hand is. */
export interface CloudProgress {
  id: string
  share: number
}

/** The storage plugins on this machine, for Settings - Files. */
export const cloudStorages = () => invoke<StorageOffer[]>('cloud_storages')
/** How the files the cloud holds under a work's folder stand. */
export const workCloud = (workId: string) => invoke<WorkCloud>('work_cloud', { workId })
/** What the cloud holds of the open space outside its works' folders
 *  (v0.262): every work's folder is placed to tell them, a moment. */
export const cloudOutsideWorks = () => invoke<OutsideWorks>('cloud_outside_works')
/** Send files up - kept here, or their places freed once they are there. */
export const cloudSend = (request: CloudSend) => invoke<CloudAsked>('cloud_send', { request })
/** Bring files back from the cloud to their places. */
export const cloudFetch = (paths: string[], language: string) =>
  invoke<CloudAsked>('cloud_fetch', { paths, language })
/** Send every file under the media folder the cloud does not hold as it stands. */
export const cloudSendEverything = (language: string) =>
  invoke<CloudAsked>('cloud_send_everything', { language })
/** Ask the cloud for the small pictures of these files - the ones on the
 *  screen - before the rest (v0.221). */
export const cloudPicturesFirst = (paths: string[]) =>
  invoke<void>('cloud_pictures_first', { paths })
/** The large picture of a file only the cloud holds, kept in the space's
 *  files; null when the cloud keeps none of it (v0.221). */
export const cloudPicture = (path: string, language: string) =>
  invoke<string | null>('cloud_picture', { path, language })
/** Ask a storage plugin for a folder before it is saved: whether it is there
 *  (v1.26). */
export const cloudCheck = (plugin: string, folder: string, language: string) =>
  invoke<boolean>('cloud_check', { plugin, folder, language })
/** How many files only the cloud set now holds (v1.26). */
export const cloudOnlyThere = () => invoke<number>('cloud_only_there')
/** Read what the cloud folder holds and take it, sending nothing. */
export const cloudTakeStock = (language: string) => invoke<Stock>('cloud_take_stock', { language })
/** The transfers of the open space, in the order they go. */
export const cloudTransfers = () => invoke<Transfer[]>('cloud_transfers')
/** Ask for a transfer no longer; one under way is stopped. */
export const cloudCancel = (id: string) => invoke<void>('cloud_cancel', { id })
/** Every failed transfer waits again; answers how many. */
export const cloudRetry = () => invoke<number>('cloud_retry')
/** How the open space's cloud and its queue stand, counted: what the title
 *  bar says (v0.261). */
export const cloudStatus = () => invoke<CloudStatus>('cloud_status')
/** Hold the queue still, or let it go on; kept across restarts (v0.261). */
export const cloudPause = (paused: boolean) => invoke<void>('cloud_pause', { paused })
/** Ask for nothing of the queue any more; answers how many went (v0.261). */
export const cloudCancelAll = () => invoke<number>('cloud_cancel_all')
/** Try a stalled queue now rather than after its rest (v0.261). */
export const cloudTryNow = () => invoke<void>('cloud_try_now')
/** What the space's files take on the disk and in the cloud, and what its
 *  rules would free now (v0.201). Every work's folder is read: seconds. */
export const storageSummary = () => invoke<FileStorage>('storage_summary')
