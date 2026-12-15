import { invoke } from '@tauri-apps/api/core'
import type {
  Compacted,
  Examination,
  HistoryKeeping,
  KeptBackup,
  Restored,
  SetAside,
  Storage,
} from '@/lib/api/types'

// Looking after the open space: its kept copies, its size, an examination of
// it, and how long its history is kept (v0.114).

/** The copies kilna keeps of the open space, newest first. */
export const keptBackups = () => invoke<KeptBackup[]>('kept_backups')
/** Put a backup back over the open space; answers with where what stood
 * before was kept, and how far the files and the restored records part. */
export const restoreBackup = (path: string) => invoke<Restored>('restore_backup', { path })
/** How much room the open space takes, by what takes it. */
export const storageReport = () => invoke<Storage>('storage_report')
/** Rewrite the database without the room it no longer uses. */
export const compactWorkspace = () => invoke<Compacted>('compact_workspace')
/** Examine the open space. Reads only. */
export const examineWorkspace = () => invoke<Examination>('examine_workspace')
/** Move the files nothing names into a folder beside the space (v0.220). */
export const setAsideStrays = () => invoke<SetAside>('set_aside_strays')
/** Return the files set aside that a record names again; how many. */
export const putBackSetAside = () => invoke<number>('put_back_set_aside')
/** Give a lost copy kilna kept its bytes again, from a file the person has. */
export const handBackFile = (assetId: string, path: string) =>
  invoke<null>('hand_back_file', { assetId, path })
/** How long the open space keeps its history, and where it goes after. */
export const historyKeeping = () => invoke<HistoryKeeping>('history_keeping')
/** Say how long the open space keeps its history: days, or 0 for good. */
export const setHistoryDays = (days: number) => invoke<HistoryKeeping>('set_history_days', { days })
