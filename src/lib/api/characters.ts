import { invoke } from '@tauri-apps/api/core'
import type { Character, Note, NotePatch, Shelf, ShelfView } from '@/lib/api/types'

// The characters (v1.20, ADR 0179): the cards of the canon that are somebody,
// and the groups they are in. A group is a shelf that holds characters, so it
// is renamed, moved and thrown away by the shelves' own commands
// (`lib/api/notes`).

/** The characters - or, with `everyKind`, everything a picture can be of. */
export const listCharacters = (everyKind: boolean) =>
  invoke<Character[]>('list_characters', { everyKind })
/** Change a character and, by name, the whole list of its groups, as one
 *  gesture; no list leaves the groups as they are. */
export const setCharacter = (id: string, patch: NotePatch, groups?: string[]) =>
  invoke<Note>('set_character', { id, patch, groups: groups ?? null })
export const listGroups = () => invoke<ShelfView[]>('list_groups')
export const createGroup = (name: string) => invoke<Shelf>('create_group', { name })
