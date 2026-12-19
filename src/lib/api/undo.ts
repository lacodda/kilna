import { invoke } from '@tauri-apps/api/core'
import type { Undoable, UndoOffer } from '@/lib/api/types'

// Taking back the last thing that changed the workspace.

/** What undo would take back right now, or the change that stops it. */
export const lastUndoable = () => invoke<UndoOffer>('last_undoable')
/** Take back that operation. Fails if something else has happened since. */
export const undoLast = (operation: string) => invoke<Undoable>('undo_last', { operation })
