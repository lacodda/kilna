import { invoke } from '@tauri-apps/api/core'
import type { MediaAnswer, MediaBatchReport, MediaMatch, MediaPick } from '@/lib/api/types'
import { bytesOf } from '@/lib/compose'

// A batch of files sorted into their works (v0.157, FR-21 21.2).

/** Match files - or the files of a folder - against a collection's works,
 *  or every work of the space. `droppedOn` is the work whose row the batch
 *  was dropped on (v0.177): what nothing else places is that work's. */
export const matchMedia = (
  paths: readonly string[],
  collectionId: string | null,
  droppedOn: string | null = null,
) => invoke<MediaMatch[]>('match_media', { paths, collectionId, droppedOn })

/** What an assistant answered about files of the batch, waiting in its chat
 *  (v0.177): read back into the table. */
export const matcherAnswers = (paths: readonly string[]) =>
  invoke<MediaAnswer[]>('matcher_answers', { paths })

/** A picture of the batch, for its row. */
export async function mediaPreview(path: string): Promise<ArrayBuffer> {
  return bytesOf(await invoke<ArrayBuffer | number[]>('media_preview', { path }))
}

/** Take the confirmed files into their works; let the others go to the
 *  recycle bin. `answers` are the assistant's proposals read into the table,
 *  answered here. */
export const takeMediaBatch = (
  picks: readonly MediaPick[],
  trash: readonly string[],
  answers: readonly string[] = [],
) => invoke<MediaBatchReport>('take_media_batch', { picks, trash, answers })
