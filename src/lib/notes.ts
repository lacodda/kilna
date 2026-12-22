import type { NewNote, Note, NoteKind, NoteState, ProfileConfig } from '@/lib/api/types'

/**
 * What a note is called in a list: its title, or its first line without the
 * markdown that dresses it. Also what a work made from an untitled idea is
 * offered as a name.
 */
export function titleOf(note: Pick<Note, 'title' | 'body'>): string {
  const title = note.title?.trim()
  if (title !== undefined && title !== '') return title
  for (const raw of note.body.split('\n')) {
    const line = raw
      .trim()
      .replace(/^(?:[#>*+-]+|\d+[.)])\s*/, '')
      .replace(/^\[[ xX]\]\s*/, '')
      .trim()
    if (line !== '') return line.length > 80 ? `${line.slice(0, 79)}…` : line
  }
  return ''
}

/** A note that fills a screen rather than a line or two: told by its title
 *  among others until it is opened (v0.239). */
export function isLongNote(body: string): boolean {
  const lines = body.split('\n').filter((line) => line.trim() !== '')
  return lines.length > 6 || body.length > 600
}

/** A note nobody has written yet: what the editor opens on (v0.233). */
export function blankNote(kind: string, tags: string[]): Note {
  return {
    id: '',
    profile_id: '',
    work_id: null,
    kind,
    title: null,
    body: '',
    attribution: null,
    tags,
    created_at: '',
    updated_at: '',
    layer: 'public',
    aliases: [],
    prompt: null,
    prompt_basis: null,
    state: 'fresh',
    medium: null,
    year: null,
    role: null,
    part: null,
    being: null,
    starred: false,
  }
}

/** Whether nothing is written in it: a kind picked or a tag put on an empty
 *  page is not a note yet. */
export function isBlankNote(note: Note): boolean {
  return (
    titleOf(note) === '' &&
    note.body.trim() === '' &&
    note.work_id === null &&
    [note.attribution, note.medium, note.year].every((part) => (part ?? '').trim() === '')
  )
}

/** A note nobody has made yet, as the backend makes one. */
export function newNoteOf(note: Note): NewNote {
  return {
    body: note.body,
    kind: note.kind,
    tags: note.tags,
    state: note.state,
    title: note.title ?? undefined,
    work_id: note.work_id ?? undefined,
    attribution: note.attribution ?? undefined,
    medium: note.medium ?? undefined,
    year: note.year ?? undefined,
  }
}

/** Tags as typed into one field: split on commas, trimmed, empties and
 *  repeats dropped, the first spelling kept. */
export function tagsFrom(text: string): string[] {
  const seen = new Set<string>()
  const out: string[] = []
  for (const raw of text.split(',')) {
    const tag = raw.trim()
    if (tag === '' || seen.has(tag.toLowerCase())) continue
    seen.add(tag.toLowerCase())
    out.push(tag)
  }
  return out
}

/** Where a material note can stand, in the order a bank reads them (ADR 0045). */
export const NOTE_STATES: readonly NoteState[] = ['fresh', 'used', 'parked', 'dropped']

/** The kind a note of `key` is, when the profile names it. */
function noteKindOf(config: ProfileConfig, key: string): NoteKind | undefined {
  return (config.note_kinds ?? []).find((kind) => kind.key === key)
}

/** Whether notes of `key` are material: spent by works, with a state. */
export function isMaterial(config: ProfileConfig, key: string | undefined): boolean {
  return key !== undefined && noteKindOf(config, key)?.material === true
}

/** Whether a note of `key` is one line, kept as a row of its own table. */
export function isLine(config: ProfileConfig, key: string | undefined): boolean {
  return key !== undefined && noteKindOf(config, key)?.line === true
}
