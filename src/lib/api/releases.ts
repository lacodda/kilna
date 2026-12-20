import { invoke } from '@tauri-apps/api/core'
import type {
  BulkOutcome,
  ComposedTask,
  GeneratedBatch,
  GeneratedFields,
  ImportedPlan,
  Move,
  NewRelease,
  Placement,
  Release,
  ReleaseAvailability,
  ReleaseFieldValue,
  ReleasePatch,
  ReleaseProposal,
  ScheduledRelease,
  Scheduling,
  ShiftPlan,
  SlotPreview,
  StartedTask,
  UnreadyWarnings,
} from '@/lib/api/types'
import type { ReleaseChanges } from '@/lib/releaseForm'

// Releases: what goes out, where and when, and what it goes out as.

export const createRelease = (release: NewRelease) => invoke<Release>('create_release', { release })
export const deleteRelease = (id: string) => invoke<string>('delete_release', { id })
// Written only through `saveRelease`, which is how a release's form is saved
// wherever it is drawn.
const updateRelease = (id: string, patch: ReleasePatch) =>
  invoke<Release>('update_release', { id, patch })
export const scheduleRelease = (id: string, slot: string) =>
  invoke<Scheduling>('schedule_release', { id, slot })
/**
 * What a day is asked about: a release that would be given it, or a work
 * with no release yet that would get one dated to it - the day's `+`, a work
 * carried from the pane (v0.111).
 */
export type Landing = { release: string } | { work: string }

/** The dry run of a landing: who is on the day, what the song would repeat
 *  there, whether the day is closed. Nothing is written. */
export const previewLanding = (landing: Landing, slot: string) =>
  'work' in landing
    ? invoke<SlotPreview>('preview_day', { workId: landing.work, slot })
    : invoke<SlotPreview>('preview_schedule', { id: landing.release, slot })
// `today` is the user's local date: the backend only knows UTC, which at a
// negative offset is already tomorrow. Says how many gaps are standing, and
// which releases due tomorrow this sweep warned about first (v0.107).
export const warnUnreadyReleases = (today: string) =>
  invoke<UnreadyWarnings>('warn_unready_releases', { today })
const setSlotPin = (id: string, pinned: boolean) => invoke<Release>('set_slot_pin', { id, pinned })
export const unscheduleRelease = (id: string) => invoke<Release>('unschedule_release', { id })

/**
 * A release's form, written: its fields through `update_release`, then the
 * pin through its own command. In that order, so a release given its first
 * date and kept in one edit has the date by the time the pin asks for one.
 */
export async function saveRelease(id: string, changes: ReleaseChanges): Promise<void> {
  if (changes.patch !== null) await updateRelease(id, changes.patch)
  if (changes.pin !== null) await setSlotPin(id, changes.pin)
}
/** Say who can still see a release that went out; null for everyone (v0.249). */
export const setAvailability = (id: string, availability: ReleaseAvailability | null) =>
  updateRelease(id, { availability })
export const unscheduleWorks = (workIds: string[]) =>
  invoke<BulkOutcome>('unschedule_works', { workIds })
// `at` is the day it went out, when that is not today: a release marked late,
// or one whose real date is known from elsewhere. Left out, the moment is now.
// `kind`: the door it went out through, when not the one planned (v0.97).
export const markReleased = (
  id: string,
  url?: string | null,
  at?: string | null,
  kind?: string | null,
) => invoke<Release>('mark_released', { id, url, at, kind })
/** Planned releases marked out in one gesture, each on the day it holds: the
 *  plans whose day passed with nobody marking them (v0.111). */
export const markReleasedBatch = (ids: string[]) =>
  invoke<BulkOutcome>('mark_released_batch', { ids })
// Undoing the mark. The link is kept - see the Rust side for why.
export const unmarkReleased = (id: string) => invoke<Release>('unmark_released', { id })
export const planLayout = (today: string) => invoke<Placement[]>('plan_layout', { today })
/** A release plan read from a CSV file: placements to preview and book as
    the layout's are, and the rows left out (v0.104). Nothing is written. */
export const readPlanImport = (path: string) => invoke<ImportedPlan>('read_plan_import', { path })
// Everything planned from `from` on, moved by `days` (negative is earlier):
// a picture to approve, written by nothing.
export const planShift = (from: string, days: number, today: string) =>
  invoke<ShiftPlan>('plan_shift', { from, days, today })
export const applyShift = (moves: Move[]) => invoke<number>('apply_shift', { moves })
// Every planned date in `from..=to` kept, or freed, in one gesture.
export const pinRange = (from: string, to: string, pinned: boolean) =>
  invoke<number>('pin_range', { from, to, pinned })
export const applyLayout = (placements: Placement[]) =>
  invoke<number>('apply_layout', { placements })
export const releaseFields = (id: string) => invoke<ReleaseFieldValue[]>('release_fields', { id })
// Keys the profile does not declare are refused: the map is open on purpose,
// but a typed key no field names could only come from a bug.
export const setReleaseFields = (id: string, values: Record<string, string>) =>
  invoke<Release>('set_release_fields', { id, values })
export const generateReleaseFields = (id: string) =>
  invoke<GeneratedFields>('generate_release_fields', { id })
// The same rendering, written nowhere: what a generation would put in the
// boxes, shown before it replaces what someone typed there.
export const previewReleaseFields = (id: string) =>
  invoke<GeneratedFields>('preview_release_fields', { id })
export const generateReleaseFieldsBatch = (ids: string[]) =>
  invoke<GeneratedBatch>('generate_release_fields_batch', { ids })
/** Write what a release goes out under in the background (v0.86): the fields
 *  nobody wrote yet are filled when the answer comes, the ones already
 *  started wait beside it as a proposal. */
export const startReleaseTask = (id: string, action: string) =>
  invoke<StartedTask>('start_release_task', { id, action })
/** What writing a release's metadata would send, without sending it. */
export const previewReleaseTask = (id: string, action: string) =>
  invoke<ComposedTask>('preview_release_task', { id, action })
/** The proposals for a release that still wait, each field beside what is
 *  written now. */
export const releaseProposals = (id: string) =>
  invoke<ReleaseProposal[]>('release_proposals', { id })
export const calendar = () => invoke<ScheduledRelease[]>('calendar')
export const releaseQueue = () => invoke<ScheduledRelease[]>('release_queue')
export const releasesForWork = (workId: string) =>
  invoke<ScheduledRelease[]>('releases_for_work', { workId })
