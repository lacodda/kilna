import { invoke } from '@tauri-apps/api/core'
import type {
  CloudAsked,
  CloudSend,
  FileStorage,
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

/** How far the file in hand is. */
export interface CloudProgress {
  id: string
  share: number
}

/** The storage plugins on this machine, for Settings - Files. */
export const cloudStorages = () => invoke<StorageOffer[]>('cloud_storages')
/** How the files the cloud holds under a work's folder stand. */
export const workCloud = (workId: string) => invoke<WorkCloud>('work_cloud', { workId })
/** Send files up - kept here, or their places freed once they are there. */
export const cloudSend = (request: CloudSend) => invoke<CloudAsked>('cloud_send', { request })
/** Bring files back from the cloud to their places. */
export const cloudFetch = (paths: string[], language: string) =>
  invoke<CloudAsked>('cloud_fetch', { paths, language })
/** Send every file under the media folder the cloud does not hold as it stands. */
export const cloudSendEverything = (language: string) =>
  invoke<CloudAsked>('cloud_send_everything', { language })
/** Read what the cloud folder holds and take it, sending nothing. */
export const cloudTakeStock = (language: string) => invoke<Stock>('cloud_take_stock', { language })
/** The transfers of the open space, in the order they go. */
export const cloudTransfers = () => invoke<Transfer[]>('cloud_transfers')
/** Ask for a transfer no longer; one under way is stopped. */
export const cloudCancel = (id: string) => invoke<void>('cloud_cancel', { id })
/** Every failed transfer waits again; answers how many. */
export const cloudRetry = () => invoke<number>('cloud_retry')
/** What the space's files take on the disk and in the cloud, and what its
 *  rules would free now (v0.201). Every work's folder is read: seconds. */
export const storageSummary = () => invoke<FileStorage>('storage_summary')
