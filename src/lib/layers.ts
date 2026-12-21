import type { CoverBricks, StyleForm, StyleType } from '@/lib/api/types'

/**
 * The layers of a picture above its style, in the order a prompt says them
 * and its contracts are read in (v0.134) - the backend's `cover::LAYERS`.
 * Each is a brick of the type of its own name.
 */
export const LAYERS = [
  'composition',
  'environment',
  'look',
  'pose',
  'angle',
  'layering',
  'lighting',
  'optics',
  'grading',
] as const satisfies readonly (keyof CoverBricks)[]

export type Layer = (typeof LAYERS)[number]

/** Whether `key` is the type of a layer: a brick of it goes into the place of
 *  its own name and into no other. */
export function isLayer(key: string): key is Layer {
  return (LAYERS as readonly string[]).includes(key)
}

/**
 * Whether a brick of `type` fills a place that asks for `form` (v0.266) - the
 * backend's `cover::fills`, which refuses what this does not offer. A layer's
 * type is drawn as pictures too, so the form alone offered a light or a look
 * as the picture's style.
 */
export function fillsPlace(type: StyleType, form: StyleForm): boolean {
  return (type.form ?? 'picture') === form && !isLayer(type.key)
}
