import { invoke } from '@tauri-apps/api/core'
import type { HeldOriginal, PictureEstimate, PicturesState, Profile } from '@/lib/api/types'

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
/** The originals the open space holds in the trash, newest first. They are
 *  brought back and let go by the trash's own commands. */
export const heldOriginals = () => invoke<HeldOriginal[]>('held_originals')
