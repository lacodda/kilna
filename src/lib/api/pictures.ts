import { invoke } from '@tauri-apps/api/core'
import type {
  BulkOutcome,
  HeldOriginal,
  PictureEstimate,
  PicturesState,
  Profile,
} from '@/lib/api/types'

// Pictures kept as WebP (v0.260, ADR 0155): a switch on the space's
// profile, a sweep that writes the pictures of works out a while, and the
// originals it holds in kilna's trash until a person lets them go. The
// backend says each step on `pictures:changed`.

/** The event said as the sweep moves on, and when an original is held,
 *  brought back or let go. */
export const PICTURES_CHANGED = 'pictures:changed'

/** The switch, the sweep, and what the trash holds of it. */
export const picturesState = () => invoke<PicturesState>('pictures_state')
/** What turning the switch on would write and free: seconds, a few of the
 *  pictures written to read what the rest would come to. */
export const picturesEstimate = () => invoke<PictureEstimate>('pictures_estimate')
/** Turn the switch on - the sweep begins at once - or off. */
export const picturesSetWebp = (on: boolean) => invoke<Profile>('pictures_set_webp', { on })
/** The originals the open space holds in the trash, newest first. */
export const heldOriginals = () => invoke<HeldOriginal[]>('held_originals')
/** Bring a held original back to its place. Commands of their own, beside
 *  the trash's: holding one is this machine's record of a file, never a
 *  gesture of the space's log, and undo does not reach it. */
export const restoreOriginal = (id: string) => invoke<void>('restore_original', { id })
export const restoreOriginals = (ids: readonly string[]) =>
  invoke<BulkOutcome>('restore_originals', { ids })
/** Let held originals go for good: their files leave the disk. */
export const purgeOriginals = (ids: readonly string[]) => invoke<number>('purge_originals', { ids })
/** Let every held original go, as emptying the trash does. */
export const emptyOriginals = () => invoke<number>('empty_originals')
