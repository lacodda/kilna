/*
 * The tags of a style's contract (FR-07): what a style needs of the picture,
 * what it gives, and what it cannot sit beside - `namespace:value`, as the
 * backend's `cover::contract` reads them. The rules here mirror
 * `check_tag`, so a tag typed wrong is said under the box rather than
 * refused by a save the person did not see (v0.175).
 */

/** The namespaces the picture itself speaks; any other is met only by what
 *  another style gives. Mirrors `cover::contract::NAMESPACES`. */
export const NAMESPACES = [
  'subject',
  'crop',
  'scenery',
  'title',
  'camera',
  'color',
  'depth',
] as const

/** How much of a person shows, closest first. Mirrors `cover::contract::CROPS`. */
const CROPS: readonly string[] = ['detail', 'head', 'bust', 'waist', 'full']

const WORD = /^[a-z0-9][a-z0-9-]*$/

/** Why a tag cannot be held, if it cannot: not `namespace:word`, or a crop
 *  there is none of. */
export type TagProblem = 'shape' | 'crop'

export function tagProblem(tag: string): TagProblem | null {
  const at = tag.indexOf(':')
  if (at < 0) return 'shape'
  const space = tag.slice(0, at)
  const value = tag.slice(at + 1)
  if (!WORD.test(space)) return 'shape'
  if (space === 'crop') {
    const crop = value.replace(/^(min|max):/, '')
    return CROPS.includes(crop) ? null : 'crop'
  }
  return WORD.test(value) ? null : 'shape'
}

/** Tags as they are stored: trimmed, lower case, the blank and the repeated
 *  left out. */
export function normalTags(tags: readonly string[]): string[] {
  const out: string[] = []
  for (const tag of tags) {
    const one = tag.trim().toLowerCase()
    if (one !== '' && !out.includes(one)) out.push(one)
  }
  return out
}

/** The first tag of `tags` that cannot be held, with why. */
export function firstProblem(tags: readonly string[]): { tag: string; problem: TagProblem } | null {
  for (const tag of normalTags(tags)) {
    const problem = tagProblem(tag)
    if (problem !== null) return { tag, problem }
  }
  return null
}

/**
 * The tags the picture itself says (v0.205), as `cover::read::picture_tags`
 * writes them - who it is of, how much of them shows, whether its ground is
 * a scene or flat, whether a title is lettered and where it stands - with a
 * crop said the way a need reads it, as the least or the most that shows.
 * What a style needs or cannot sit beside is mostly one of these; what it
 * gives is never what the picture already says.
 */
export const PICTURE_TAGS: readonly string[] = [
  'subject:person',
  'subject:object',
  'subject:none',
  'crop:min:head',
  'crop:min:bust',
  'crop:min:waist',
  'crop:min:full',
  'crop:max:detail',
  'crop:max:head',
  'crop:max:bust',
  'scenery:yes',
  'scenery:flat',
  'title:present',
  'depth:front',
  'depth:middle',
  'depth:back',
]

/** What the other styles give, in order and once each: the words a contract
 *  meets them in (v0.205). A tag nobody gives is met by nothing, so a need
 *  spelled a little apart from one given - `colour:mono` beside `color:mono`
 *  - never holds. */
export function givenByOthers(
  contracts: readonly ({ provides?: readonly string[] } | null | undefined)[],
): string[] {
  return [...new Set(contracts.flatMap((one) => normalTags(one?.provides ?? [])))].sort()
}
