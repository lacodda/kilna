import { invoke } from '@tauri-apps/api/core'
import type { StudioDone, StudioPack, WentOut } from '@/lib/api/types'
import { today } from '@/lib/month'

// A batch put out by hand (v0.159, FR-22 22.1), on whatever places its
// releases go out at (v0.180).

/** The steps of a pack: these works' releases still to go out, with what
 *  their places are handed made. */
export const studioPack = (workIds: readonly string[]) =>
  invoke<StudioPack>('studio_pack', { workIds, today: today() })

/** Keep the link the platform gave back: out once its moment has come,
 *  booked before. */
export const studioLink = (releaseId: string, url: string) =>
  invoke<StudioDone>('studio_link', { releaseId, url, today: today() })

/** Mark out the releases booked on their platforms whose moment has come,
 *  and name them (ADR 0099). */
export const markDueReleases = () => invoke<WentOut[]>('mark_due_releases', { today: today() })
