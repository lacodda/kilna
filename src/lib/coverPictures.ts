import type { Asset } from '@/lib/api/types'

/** The kinds a picture of a cover has: the final one, and the rest. */
export const COVER = 'cover'
export const CANDIDATE = 'candidate'

/** Whether a work's file is a picture of its cover. */
export function isCoverPicture(asset: Asset): boolean {
  return asset.kind === COVER || asset.kind === CANDIDATE
}
