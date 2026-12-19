import { invoke } from '@tauri-apps/api/core'
import type { BulkOutcome, Deletion } from '@/lib/api/types'

// The trash: nothing leaves for good until it is emptied.

export const listDeletions = () => invoke<Deletion[]>('list_deletions')
export const restoreDeletion = (id: string) => invoke<void>('restore_deletion', { id })
export const purgeDeletion = (id: string) => invoke<void>('purge_deletion', { id })
export const restoreDeletions = (ids: readonly string[]) =>
  invoke<BulkOutcome>('restore_deletions', { ids })
export const purgeDeletions = (ids: readonly string[]) => invoke<number>('purge_deletions', { ids })
export const emptyTrash = () => invoke<number>('empty_trash')
