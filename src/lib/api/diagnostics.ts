import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  Channel,
  Diagnostics,
  NewKilna,
  StartRefusal,
  Update,
  UpdateChannel,
  UpdateCheck,
} from '@/lib/api/types'

// What to send when something went wrong, and whether a newer kilna is out
// (v0.162).

export const diagnostics = () => invoke<Diagnostics>('diagnostics')

/** The report as text to paste into an issue. */
export const diagnosticsText = () => invoke<string>('diagnostics_text')

/** The newer releases the last look found: kilna's and its plugins'. */
export const listUpdates = () => invoke<Update[]>('list_updates')
/** Ask the project's releases whether a newer kilna is out. */
export const checkUpdate = () => invoke<UpdateCheck>('check_update')

/** Which line of kilna's this machine follows, and where it leads (v1.38). */
export const updateChannel = () => invoke<UpdateChannel>('update_channel')
/** Follow another one. Nothing is installed by it. */
export const setUpdateChannel = (channel: Channel) =>
  invoke<UpdateChannel>('set_update_channel', { channel })

/** The newer kilna with what it brings; null when this is the newest (v1.28). */
export const newKilna = () => invoke<NewKilna | null>('new_kilna')
/** Bring the newer kilna down and install it: this one ends. */
export const updateKilna = () => invoke<void>('update_kilna')
/** Why there is no space in the window (v1.40.1): the data is a newer kilna's.
 *  Null in a kilna that started. */
export const startRefusal = () => invoke<StartRefusal | null>('start_refusal')
/** Put the newer kilna back over the data it left. */
export const takeNewerKilna = (early: boolean) => invoke<void>('take_newer_kilna', { early })
/** Open the copies taken before it, today's data kept beside them: this
 *  kilna starts again. */
export const goBackToCopies = () => invoke<void>('go_back_to_copies')
/** Hear how far the download is, from 0 to 1. */
export const onUpdateProgress = (handler: (share: number) => void): Promise<UnlistenFn> =>
  listen<number>('app:update-progress', (event) => handler(event.payload))
