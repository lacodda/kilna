import { invoke } from '@tauri-apps/api/core'
import type { MarginNote, MarginNotePatch, NewMarginNote, PlacedNote } from '@/lib/api/types'

// The notes in the margin of a version (v1.38, ADR 0195).

/** The notes a version shows - its own and those of the versions it follows -
 *  each at its lines here. */
export const listMarginNotes = (versionId: string) =>
  invoke<PlacedNote[]>('list_margin_notes', { versionId })
export const createMarginNote = (note: NewMarginNote) =>
  invoke<MarginNote>('create_margin_note', { note })
export const updateMarginNote = (id: string, patch: MarginNotePatch) =>
  invoke<MarginNote>('update_margin_note', { id, patch })
export const deleteMarginNote = (id: string) => invoke<null>('delete_margin_note', { id })
