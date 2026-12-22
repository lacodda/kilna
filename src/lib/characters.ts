import type {
  Being,
  CastPart,
  Character,
  DescriptionState,
  NoteKind,
  ProfileConfig,
  Reach,
  ShelfView,
} from '@/lib/api/types'

/*
 * The characters as a screen narrows and groups them (v1.20, ADR 0179). What
 * each one is comes from the backend whole; nothing here counts anything.
 */

export const PARTS: readonly CastPart[] = ['main', 'supporting', 'episodic']
export const BEINGS: readonly Being[] = ['human', 'animal', 'other']
export const REACHES: readonly Reach[] = ['clips', 'pictures', 'texts', 'nowhere']
export const DESCRIPTIONS: readonly DescriptionState[] = ['fresh', 'stale', 'missing', 'noPictures']

/** The value of a filter for the characters nothing was said of. */
export const UNSAID = '(unsaid)'

/** The kinds of card that are somebody. */
export function characterKindsOf(config: ProfileConfig): NoteKind[] {
  return (config.note_kinds ?? []).filter(
    (kind) => kind.character === true && kind.root !== true && (kind.sections ?? []).length > 0,
  )
}

/** Whether the craft has characters at all. */
export function hasCharacters(config: ProfileConfig): boolean {
  return characterKindsOf(config).length > 0
}

/** What the characters are narrowed to; an empty string narrows nothing. */
export interface CastFilter {
  text: string
  part: string
  group: string
  reach: string
  being: string
  description: string
  waiting: boolean
  starred: boolean
  voiced: boolean
}

export const NO_FILTER: CastFilter = {
  text: '',
  part: '',
  group: '',
  reach: '',
  being: '',
  description: '',
  waiting: false,
  starred: false,
  voiced: false,
}

/** Whether anything is narrowed. */
export function isNarrowed(filter: CastFilter): boolean {
  return (Object.keys(NO_FILTER) as (keyof CastFilter)[]).some((key) => {
    const value = filter[key]
    return typeof value === 'string' ? value.trim() !== '' : value
  })
}

/** Whether what was typed is in a character's name, role or looks. */
function says(one: Character, text: string): boolean {
  const needle = text.trim().toLocaleLowerCase()
  if (needle === '') return true
  return [one.card.title, one.role, ...one.card.aliases, ...one.features].some(
    (words) => words?.toLocaleLowerCase().includes(needle) === true,
  )
}

export function narrowed(cast: readonly Character[], filter: CastFilter): Character[] {
  const is = (wanted: string, value: string | null) => wanted === '' || (value ?? UNSAID) === wanted
  return cast.filter(
    (one) =>
      says(one, filter.text) &&
      is(filter.part, one.part) &&
      is(filter.reach, one.reach) &&
      is(filter.being, one.being) &&
      is(filter.description, one.description) &&
      (filter.group === '' ||
        (filter.group === UNSAID ? one.groups.length === 0 : one.groups.includes(filter.group))) &&
      (!filter.waiting || one.card.drafts > 0) &&
      (!filter.starred || one.starred) &&
      (!filter.voiced || one.voiced),
  )
}

export const GROUPINGS = ['none', 'group', 'reach', 'part', 'being'] as const
export type Grouping = (typeof GROUPINGS)[number]

/** Some of the characters under one heading. */
export interface Company {
  /** What they have in common: a group's id, a word of the code, `UNSAID`. */
  key: string
  people: Character[]
}

/**
 * The characters under headings, in the order the headings have of their own:
 * the groups in their owner's, the parts from the main ones down. A character
 * in two groups stands under both - with `once`, only under the first, for a
 * map, where nobody can stand in two places.
 */
export function companies(
  cast: readonly Character[],
  by: Grouping,
  groups: readonly ShelfView[],
  once = false,
): Company[] {
  if (by === 'none') return cast.length === 0 ? [] : [{ key: '', people: [...cast] }]
  const keysOf = (one: Character): readonly string[] => {
    if (by !== 'group') return [one[by] ?? UNSAID]
    const own = groups.map((group) => group.id).filter((id) => one.groups.includes(id))
    if (own.length === 0) return [UNSAID]
    return once ? own.slice(0, 1) : own
  }
  const order: readonly string[] =
    by === 'group'
      ? groups.map((group) => group.id)
      : by === 'reach'
        ? REACHES
        : by === 'part'
          ? PARTS
          : BEINGS
  return [...order, UNSAID]
    .map((key) => ({ key, people: cast.filter((one) => keysOf(one).includes(key)) }))
    .filter((company) => company.people.length > 0)
}
