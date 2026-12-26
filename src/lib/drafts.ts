/**
 * Unsaved version text, kept across restarts.
 *
 * A draft is not a version yet — it has no revision, no history and nothing
 * points at it — so it does not belong in the database. But losing a page of
 * writing because a window was closed is the kind of thing a writing tool is
 * never forgiven for, so it is not kept only in memory either.
 *
 * `localStorage` is the middle: survives a restart, costs no schema, and is
 * cleared the moment the text becomes a real version.
 */

const PREFIX = 'kilna.draft'

/** One slot per work and role: two roles are two independent drafts. */
function slot(workId: string, role: string): string {
  return `${PREFIX}.${workId}.${role}`
}

export function readDraft(workId: string, role: string): string {
  try {
    return localStorage.getItem(slot(workId, role)) ?? ''
  } catch {
    // Storage can be unavailable or full; a lost draft is bad, a crashed
    // editor is worse.
    return ''
  }
}

export function writeDraft(workId: string, role: string, body: string): void {
  try {
    if (body === '') localStorage.removeItem(slot(workId, role))
    else localStorage.setItem(slot(workId, role), body)
  } catch {
    // Nothing to do about a full disk here; the text is still on screen.
  }
}

export function clearDraft(workId: string, role: string): void {
  writeDraft(workId, role, '')
}

/**
 * Drop every draft belonging to a work.
 *
 * Called when the work itself is deleted for good, so the trash does not leave
 * orphan text behind that nothing can ever reach.
 */
export function clearDraftsFor(workId: string): void {
  try {
    const doomed = Object.keys(localStorage).filter((key) => key.startsWith(`${PREFIX}.${workId}.`))
    for (const key of doomed) localStorage.removeItem(key)
  } catch {
    // Same reasoning as above.
  }
}

/**
 * A score being given and not yet recorded (v0.198): the marks on the
 * scales, the reason, and the draft picked to judge.
 *
 * Kept the way unsaved version text is, for the same reason: marking five
 * axes of seven, looking something up on Overview and coming back to empty
 * scales is the judging done twice. It sits in the work's own slots, so the
 * work deleted for good takes it along (`clearDraftsFor`).
 */
export interface ScoreDraft {
  axes: Record<string, number>
  note: string
  /** The version picked to judge; empty for the default. */
  version: string
}

/** Not a role: a profile's role keys are identifiers, and this is not one. */
const SCORE = '#score'
/** An old work being scored again (v1.39): a slot of its own, so neither it nor
 *  a score half given on the card writes over the other. */
export const SCORE_AGAIN = '#score-again'

export function readScoreDraft(workId: string, slot = SCORE): ScoreDraft | undefined {
  const raw = readDraft(workId, slot)
  if (raw === '') return undefined
  try {
    const parsed = JSON.parse(raw) as Partial<ScoreDraft>
    const axes: Record<string, number> = {}
    for (const [key, value] of Object.entries(parsed.axes ?? {})) {
      if (typeof value === 'number' && Number.isFinite(value)) axes[key] = value
    }
    return {
      axes,
      note: typeof parsed.note === 'string' ? parsed.note : '',
      version: typeof parsed.version === 'string' ? parsed.version : '',
    }
  } catch {
    // A slot written by something else reads as no draft, not as a crash.
    return undefined
  }
}

/** Keeps the draft; one with nothing in it is no draft, and goes. */
export function writeScoreDraft(workId: string, draft: ScoreDraft, slot = SCORE): void {
  const empty =
    Object.keys(draft.axes).length === 0 && draft.note.trim() === '' && draft.version === ''
  writeDraft(workId, slot, empty ? '' : JSON.stringify(draft))
}

export function clearScoreDraft(workId: string, slot = SCORE): void {
  writeDraft(workId, slot, '')
}
