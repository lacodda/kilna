import { invoke } from '@tauri-apps/api/core'
import type { Mixtape, MixtapePatch, NewMixtape } from '@/lib/api/types'

/** The player's queues kept under a name (v1.34). */

export const listMixtapes = () => invoke<Mixtape[]>('list_mixtapes')
export const createMixtape = (mixtape: NewMixtape) => invoke<Mixtape>('create_mixtape', { mixtape })
export const updateMixtape = (id: string, patch: MixtapePatch) =>
  invoke<Mixtape>('update_mixtape', { id, patch })
export const deleteMixtape = (id: string) => invoke<null>('delete_mixtape', { id })
