import type { Label, NoteKind, ProfileConfig } from '@/lib/api/types'
import type { ProfilePart } from '@/lib/profileProblems'
import { sameValue } from '@/lib/profileDraft'
import { stagesOf } from '@/lib/stages'

/*
 * A profile read against the one it stands on (v1.40, ADR 0209).
 *
 * The editor holds the profile whole; the base is the shipped profile it grew
 * from. Which entry is the base's and which its owner's is read by comparing
 * the two, entry by entry, over the draft - so a row says "yours" as it is
 * typed, not once it is saved, and an entry changed back to the base's words
 * is the base's again.
 */

export interface Keyed {
  key: string
}

/** Where an entry stands: as the base has it, changed here, or only here. */
export type Standing = 'base' | 'own' | 'added'

const listName = (at: string) => at.split('/').at(-1) ?? at

/** The field of an entry that is a list of rows of its own. */
const OWN_LISTS: Readonly<Record<string, string>> = {
  collection_kinds: 'fields',
  release_kinds: 'fields',
  note_kinds: 'sections',
}

/**
 * What a row of a list shows of its entry: all of it, but for the parts that
 * are lists of their own elsewhere on the screen. A kind of work is its word
 * in the craft's list, and a status changed is not the word's change.
 */
function shown(at: string, entry: Keyed): Record<string, unknown> {
  const fields = Object.entries(entry).filter(([field]) => {
    if (listName(at) === 'work_kinds') return field === 'key' || field === 'label'
    return OWN_LISTS[listName(at)] !== field
  })
  return Object.fromEntries(fields)
}

/** The entries of a list, by the way to it: `work_kinds/song/axes`. */
export function listAt(config: ProfileConfig, at: string): readonly Keyed[] {
  let reached: unknown = config
  for (const step of at.split('/')) {
    if (Array.isArray(reached)) {
      reached = (reached as Keyed[]).find((entry) => entry.key === step)
    } else if (typeof reached === 'object' && reached !== null) {
      reached = (reached as Record<string, unknown>)[step]
    } else {
      return []
    }
  }
  return Array.isArray(reached) ? (reached as Keyed[]) : []
}

export function standingOf(at: string, entry: Keyed, base: Keyed | undefined): Standing {
  if (base === undefined) return 'added'
  return sameValue(shown(at, entry), shown(at, base)) ? 'base' : 'own'
}

/** The entry as the base has it, keeping what its row does not show: a kind's
 *  word goes back without its statuses. */
export function asBase<T extends Keyed>(at: string, entry: T, base: T): T {
  const seen = new Set(Object.keys(shown(at, { ...base, ...entry })))
  const kept = Object.entries(entry).filter(([field]) => !seen.has(field))
  return { ...(shown(at, base) as unknown as T), ...Object.fromEntries(kept) }
}

/** The base's entries a list no longer has. */
export function goneFrom<T extends Keyed>(base: readonly T[], entries: readonly Keyed[]): T[] {
  const kept = new Set(entries.map((entry) => entry.key))
  return base.filter((entry) => !kept.has(entry.key))
}

/** The list with an entry of the base back in its place: after the nearest
 *  entry it follows there that the list still has. */
export function withBack<T extends Keyed>(
  entries: readonly T[],
  base: readonly T[],
  key: string,
): T[] {
  const from = base.findIndex((entry) => entry.key === key)
  const entry = base[from]
  if (entry === undefined) return [...entries]
  const before = base
    .slice(0, from)
    .reverse()
    .map((one) => entries.findIndex((held) => held.key === one.key))
    .find((index) => index >= 0)
  const at = before === undefined ? 0 : before + 1
  return [...entries.slice(0, at), entry, ...entries.slice(at)]
}

/** What the base says where an entry differs from it: its word, its numbers,
 *  and how many other fields there are. */
export interface Was {
  label?: Label
  weight?: number
  min?: number
  others: number
}

export function wasInBase(at: string, entry: Keyed, base: Keyed): Was {
  const mine = shown(at, entry)
  const theirs = shown(at, base)
  const was: Was = { others: 0 }
  for (const field of new Set([...Object.keys(theirs), ...Object.keys(mine)])) {
    if (sameValue(mine[field], theirs[field])) continue
    if (field === 'label') was.label = theirs.label as Label
    else if (field === 'weight' && typeof theirs.weight === 'number') was.weight = theirs.weight
    else if (field === 'min' && typeof theirs.min === 'number') was.min = theirs.min
    else was.others += 1
  }
  return was
}

/** The lists of a kind of work the editor shows. */
const KIND_LISTS = [
  'statuses',
  'version_roles',
  'axes',
  'tiers',
  'release_kinds',
  'shot_types',
  'layers',
  'scene_blocks',
] as const

/** What the editor shows beside the lists, by the part it is on. */
const CRAFT_FIELDS = ['rhythm', 'cover_ideas', 'cover_references', 'guard'] as const
const KIND_FIELDS = [
  'icon',
  'colour',
  'tabs',
  'cover',
  'frame',
  'conception',
  'lab',
  'excerpt',
  'scene_seconds',
  'made_title',
  'folder',
  'file',
] as const

/** Every list and field a part of the editor shows. */
function shownIn(
  part: ProfilePart,
  config: ProfileConfig,
): { lists: string[]; fields: readonly string[]; of: string } {
  if (part === 'craft') {
    return {
      lists: [
        'work_kinds',
        'collection_kinds',
        ...config.collection_kinds.map((kind) => `collection_kinds/${kind.key}/fields`),
        'marks',
        'stages',
        'style_types',
        'boards',
      ],
      fields: CRAFT_FIELDS,
      of: '',
    }
  }
  if (part === 'fields') return { lists: ['work_meta_fields'], fields: [], of: '' }
  if (part === 'vibe') {
    return { lists: ['vibe/moods', 'vibe/characters', 'vibe/complexities'], fields: [], of: '' }
  }
  if (part === 'canon') {
    const cards = (config.note_kinds ?? []).filter(isCard)
    return {
      lists: [
        'note_kinds',
        ...cards.map((kind) => `note_kinds/${kind.key}/sections`),
        'relation_kinds',
      ],
      fields: [],
      of: '',
    }
  }
  if (part.startsWith('kind:')) {
    const at = `work_kinds/${part.slice('kind:'.length)}`
    const doors = listAt(config, `${at}/release_kinds`)
    return {
      lists: [
        ...KIND_LISTS.map((list) => `${at}/${list}`),
        ...doors.map((door) => `${at}/release_kinds/${door.key}/fields`),
      ],
      fields: KIND_FIELDS,
      of: at,
    }
  }
  return { lists: [], fields: [], of: '' }
}

const isCard = (kind: NoteKind) => (kind.sections ?? []).length > 0

/** The document an entry's plain fields are in: the profile, or one kind. */
export function partAt(config: ProfileConfig, at: string): Record<string, unknown> | undefined {
  if (at === '') return config as unknown as Record<string, unknown>
  const [list, key] = at.split('/') as [string, string]
  return listAt(config, list).find((entry) => entry.key === key) as
    Record<string, unknown> | undefined
}

/** The rows the editor draws of a list: the stops a profile leaves out filled
 *  in, and of the kinds of note the cards alone. */
function rowsOf(config: ProfileConfig, at: string): readonly Keyed[] {
  if (at === 'stages') return stagesOf(config)
  if (at === 'note_kinds') return (config.note_kinds ?? []).filter(isCard)
  return listAt(config, at)
}

/** How much of a part is the base's, and how much its owner's: rows changed,
 *  added and taken out. */
export function counted(
  base: ProfileConfig,
  mine: ProfileConfig,
  part: ProfilePart,
): { base: number; own: number } {
  const { lists, fields, of } = shownIn(part, mine)
  const sum = { base: 0, own: 0 }
  for (const at of lists) {
    const theirs = rowsOf(base, at)
    const entries = rowsOf(mine, at)
    for (const entry of entries) {
      const standing = standingOf(
        at,
        entry,
        theirs.find((one) => one.key === entry.key),
      )
      if (standing === 'base') sum.base += 1
      else sum.own += 1
    }
    sum.own += goneFrom(theirs, entries).length
  }
  const [was, is] = [partAt(base, of), partAt(mine, of)]
  if (was !== undefined && is !== undefined) {
    sum.own += fields.filter((field) => !sameValue(was[field], is[field])).length
  }
  return sum
}
