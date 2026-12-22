import { invoke } from '@tauri-apps/api/core'
import type { Undoable, UndoOffer, WorkChange } from '@/lib/api/types'

// Taking back the last thing that changed the workspace.

/** What undo would take back right now, or the change that stops it. */
export const lastUndoable = () => invoke<UndoOffer>('last_undoable')
/** Take back that operation. Fails if something else has happened since. */
export const undoLast = (operation: string) => invoke<Undoable>('undo_last', { operation })

/** What the last undo took back, while nothing has been done since. */
export const lastUndone = () => invoke<Undoable | null>('last_undone')
/** Do it again. */
export const redoLast = (operation: string) => invoke<Undoable>('redo_last', { operation })

/** The changes of a work that still stand, newest first. */
export const workChanges = (workId: string) => invoke<WorkChange[]>('work_changes', { workId })
/** Take back one of them and leave what came after. Fails if something later
    stands on it. */
export const undoChange = (operation: string) => invoke<Undoable>('undo_change', { operation })
