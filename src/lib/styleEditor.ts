import { useSyncExternalStore } from 'react'
import type { LinePick } from '@/lib/api/types'
import { openTool } from '@/lib/dock'
import { fromSpace, keepInSpace, spaceKept } from '@/lib/spaceStore'

/**
 * What the style editor has open (v1.31): the work, the version of its style,
 * and the lines changed and not saved yet - each beside the version it was
 * changed from, so stepping to another version, or to another song, puts
 * nothing away for good.
 *
 * Kept for the space, as the drafts of a new version are: a line half built
 * is there after the window is closed.
 */
export interface StyleEditorState {
  work: string | null
  /** The trial of that work whose text it is on, for an experiment (v1.32). */
  trial: string | null
  /** The version picked by hand; null: the one the role reads as. */
  version: string | null
  drafts: Readonly<Record<string, LinePick[]>>
}

/** The style editor among the dock's tools. */
export const STYLE_EDITOR = 'style'

const NAME = 'styleEditor'

/** Lines kept unsaved; past this the oldest is let go. */
const DRAFTS_MOST = 20

const EMPTY: StyleEditorState = { work: null, trial: null, version: null, drafts: {} }

/** The name a line stands under: the version it was changed from, or the
 *  work's first style. */
export const draftOf = (workId: string, versionId: string | null): string =>
  versionId ?? `new:${workId}`

const isPick = (value: unknown): value is LinePick =>
  typeof value === 'object' &&
  value !== null &&
  typeof (value as LinePick).text === 'string' &&
  ['string', 'undefined'].includes(typeof (value as LinePick).type_key)

const isState = (value: unknown): value is StyleEditorState => {
  if (typeof value !== 'object' || value === null) return false
  const { work, trial, version, drafts } = value as Record<string, unknown>
  return (
    (work === null || typeof work === 'string') &&
    (trial === null || typeof trial === 'string') &&
    (version === null || typeof version === 'string') &&
    typeof drafts === 'object' &&
    drafts !== null &&
    Object.values(drafts).every((line) => Array.isArray(line) && line.every(isPick))
  )
}

let held: { space: string | undefined; state: StyleEditorState } | null = null
const listeners = new Set<() => void>()

function read(): StyleEditorState {
  const space = spaceKept()
  if (held === null || held.space !== space) {
    held = { space, state: fromSpace(NAME, isState) ?? EMPTY }
  }
  return held.state
}

function change(next: Partial<StyleEditorState>): void {
  const state = { ...read(), ...next }
  held = { space: spaceKept(), state }
  keepInSpace(NAME, state)
  listeners.forEach((hear) => hear())
}

const subscribe = (hear: () => void) => {
  listeners.add(hear)
  return () => {
    listeners.delete(hear)
  }
}

export const useStyleEditor = (): StyleEditorState => useSyncExternalStore(subscribe, read)

/** The work the editor is on, and the version of its style. */
export function editStyleOf(work: string, version: string | null = null): void {
  const now = read()
  if (now.work !== work || now.version !== version || now.trial !== null)
    change({ work, version, trial: null })
}

/** The trial of an experiment's board the editor is on. */
export function editTrial(work: string, trial: string): void {
  const now = read()
  if (now.work !== work || now.trial !== trial) change({ work, trial, version: null })
}

/** Open the editor in the dock on a work's style. */
export function openStyleEditor(work: string, version: string | null = null): void {
  editStyleOf(work, version)
  openTool(STYLE_EDITOR)
}

/** Open the editor in the dock on a trial's text. */
export function openTrialEditor(work: string, trial: string): void {
  editTrial(work, trial)
  openTool(STYLE_EDITOR)
}

/** Keep a changed line; null lets it go. */
export function keepLine(name: string, line: LinePick[] | null): void {
  // Written last is kept longest, whatever it was called before.
  const kept = Object.entries(read().drafts).filter(([other]) => other !== name)
  if (line !== null) kept.push([name, line])
  change({ drafts: Object.fromEntries(kept.slice(-DRAFTS_MOST)) })
}

/** For the tests: read storage again, as a start does. */
export const forgetStyleEditor = (): void => {
  held = null
}
