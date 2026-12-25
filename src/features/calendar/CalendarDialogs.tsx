import type { Dispatch, SetStateAction } from 'react'
import { useTranslation } from 'react-i18next'
import type { ScheduledRelease, TimeOff } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { today } from '@/lib/month'
import type { Publisher } from '@/lib/publishers'
import { ConfirmAction } from '@/components/ConfirmAction'
import { MarkReleasedDialog } from '@/components/MarkReleasedDialog'
import { PickWorkDialog } from '@/components/PickWorkDialog'
import { PastDayDialog } from '@/features/calendar/PastDayDialog'
import { ReleaseEditor } from '@/features/calendar/ReleaseEditor'
import { ShiftDialog, type ShiftStart } from '@/features/calendar/ShiftDialog'
import { TimeOffDialog, type TimeOffStart } from '@/features/calendar/TimeOffDialog'
import type { CalendarActions } from '@/features/calendar/useCalendarActions'
import { CheckAvailability } from '@/features/releases/CheckAvailability'
import { FindLinks } from '@/features/releases/FindLinks'
import { PostPins } from '@/features/releases/PostPins'
import { PublishQueue } from '@/features/releases/PublishQueue'
import { StudioPack } from '@/features/releases/StudioPack'

/**
 * Which of the calendar's dialogs is open, and on what. One at a time, which
 * is how they are used: the editor hands over to the release dialog, and
 * nothing else opens over another.
 */
export type CalendarDialog =
  | { kind: 'edit'; releaseId: string }
  /** `day` is the one it was just put on, before the calendar says so. */
  | { kind: 'release'; releaseId: string; day?: string }
  | { kind: 'fill'; date: string }
  /** Let go over a day that has passed, and not put there yet (v0.237). */
  | { kind: 'past'; id: string; date: string; title: string; release: boolean }
  | { kind: 'fields' }
  | { kind: 'timeOff'; start: TimeOffStart }
  | { kind: 'shift'; start: ShiftStart }
  | { kind: 'putOut'; workIds: readonly string[] }
  | { kind: 'queue'; publisher: Publisher; releases: readonly ScheduledRelease[] }
  | { kind: 'links'; publisher: Publisher }
  | { kind: 'pins'; publisher: Publisher }
  | { kind: 'availability'; publisher: Publisher }
  | null

interface Props {
  dialog: CalendarDialog
  /** The screen's setter: closing reads what is open NOW, not at render. */
  onDialog: Dispatch<SetStateAction<CalendarDialog>>
  /** Everything with a date, for the release a dialog is about. */
  slots: readonly ScheduledRelease[]
  /** The period's planned releases the fields batch writes. */
  planned: string[]
  /** The days the calendar is closed. */
  spans: readonly TimeOff[]
  actions: CalendarActions
  /** The works with a release waiting for a day. */
  waiting: ReadonlySet<string>
  onOpenWork: (workId: string, tab?: string) => void
  /** A work chosen for a day. */
  onFill: (workId: string, date: string) => void
  /** What was let go over a passed day put on it: as planned, or as out. */
  onPast: (id: string, date: string, out: boolean) => void
}

/**
 * The calendar's dialogs, wired to the writes they end in.
 *
 * Each closes only itself: the editor's "Mark released" opens the release
 * dialog and then closes the editor, in one batch, and a close that took
 * whatever was open would take the dialog it had just handed over to. So a
 * close asks the state as it stands when it runs, not as it stood at render.
 */
export function CalendarDialogs({
  dialog,
  onDialog,
  slots,
  planned,
  spans,
  actions,
  onOpenWork,
  onFill,
  onPast,
  waiting,
}: Props) {
  const { t } = useTranslation()

  /** Close `kind` if it is still the one open. */
  const close = (kind: NonNullable<CalendarDialog>['kind']) => (open: boolean) => {
    if (!open) onDialog((current) => (current?.kind === kind ? null : current))
  }

  // Found afresh on every render rather than held in state: pinning from
  // inside the dialog otherwise left the tick unmoved until it was closed and
  // opened again. An invalidated query keeps serving what it has while it
  // refetches, so the row does not vanish out from under the dialog - checked
  // by pinning with the dialog open.
  const find = (id: string) => slots.find((entry) => entry.id === id) ?? null

  return (
    <>
      {/* The day's plus: which work goes out here. Booking it is one call -
          a release of the work's own first door, dated to the day that was
          pressed. A work whose kind has no door cannot go out at all, and
          says so rather than booking nothing. */}
      <PickWorkDialog
        open={dialog?.kind === 'fill'}
        onOpenChange={close('fill')}
        title={t('calendar.fillDay', {
          date: dialog?.kind === 'fill' ? formatDay(dialog.date) : '',
        })}
        // The day it is chosen for: what the highlighted work's song would
        // repeat there is said in the dialog, before anything is booked
        // (v0.111) - the last way onto a day that said it only afterwards.
        day={dialog?.kind === 'fill' ? dialog.date : undefined}
        // A work whose release only waits for a day is what a day is mostly
        // filled with: listed first (v1.0), and dated rather than doubled.
        waiting={waiting}
        onPick={(work) => {
          if (dialog?.kind === 'fill') onFill(work.work_id, dialog.date)
        }}
      />

      <PastDayDialog
        date={dialog?.kind === 'past' ? dialog.date : null}
        title={dialog?.kind === 'past' ? dialog.title : ''}
        release={dialog?.kind === 'past' && dialog.release}
        onOpenChange={close('past')}
        onPlace={() => {
          if (dialog?.kind !== 'past') return
          onDialog(null)
          onPast(dialog.id, dialog.date, false)
        }}
        onOut={() => {
          if (dialog?.kind !== 'past') return
          onDialog(null)
          onPast(dialog.id, dialog.date, true)
        }}
      />

      <ReleaseEditor
        release={dialog?.kind === 'edit' ? find(dialog.releaseId) : null}
        onOpenChange={close('edit')}
        onSaved={actions.settle}
        onOpenWork={onOpenWork}
        onMarkReleased={(id) => onDialog({ kind: 'release', releaseId: id })}
        onUnschedule={(id) => actions.unschedule.mutate(id)}
      />

      {/* The same dialog the Releases tab marks with. The calendar had its
          own prompt that asked only for the link, so the day a release went
          out was always the moment of the click - and a mark made the day
          after was quietly wrong (decision 02.09: the person names the day). */}
      <MarkReleasedDialog
        release={dialog?.kind === 'release' ? onDay(find(dialog.releaseId), dialog.day) : null}
        today={today()}
        onOpenChange={close('release')}
        onConfirm={(id, url, at, kind) => actions.release.mutate({ id, url, at, kind })}
      />

      {/* The closed days. A span that closes days something is booked on
          offers to move them out: the shift dialog, opened on the span. */}
      <TimeOffDialog
        open={dialog?.kind === 'timeOff'}
        onOpenChange={close('timeOff')}
        start={dialog?.kind === 'timeOff' ? dialog.start : NO_TIME_OFF}
        spans={spans}
        slots={slots}
        onShiftOut={(from, days) => onDialog({ kind: 'shift', start: { from, days } })}
      />

      <ShiftDialog
        open={dialog?.kind === 'shift'}
        onOpenChange={close('shift')}
        start={dialog?.kind === 'shift' ? dialog.start : NO_SHIFT}
        onPreview={(from, days) => actions.previewShift.mutate({ from, days })}
        previewing={actions.previewShift.isPending}
      />

      {/* The coming days put out by hand. The batch is the one it was opened
          on: each link kept changes the calendar behind it, and a batch read
          afresh would lose the steps already walked. */}
      {dialog?.kind === 'putOut' && (
        <StudioPack workIds={dialog.workIds} onClose={() => close('putOut')(false)} />
      )}

      {/* The period put out through a plugin (v0.226): the queue is the one
          it was opened on, for the reason the walk by hand is. */}
      {dialog?.kind === 'queue' && (
        <PublishQueue
          publisher={dialog.publisher}
          releases={dialog.releases}
          onClose={() => close('queue')(false)}
        />
      )}
      {dialog?.kind === 'links' && (
        <FindLinks publisher={dialog.publisher} onClose={() => close('links')(false)} />
      )}
      {dialog?.kind === 'availability' && (
        <CheckAvailability
          publisher={dialog.publisher}
          onClose={() => close('availability')(false)}
        />
      )}
      {dialog?.kind === 'pins' && (
        <PostPins publisher={dialog.publisher} onClose={() => close('pins')(false)} />
      )}

      {/* Always asked, unlike the single release's button: this replaces the
          wording of a whole month at once, and that is a great deal to walk
          back one release at a time. */}
      <ConfirmAction
        open={dialog?.kind === 'fields'}
        onOpenChange={close('fields')}
        title={t('calendar.fields.title')}
        description={t('calendar.fields.body', { count: planned.length })}
        actionLabel={t('calendar.fields.confirm')}
        onConfirm={() => {
          onDialog(null)
          actions.fillFields.mutate(planned)
        }}
      />
    </>
  )
}

/** A release as it stands once the day just given to it is read back. */
const onDay = (release: ScheduledRelease | null, day: string | undefined) =>
  release === null || day === undefined ? release : { ...release, scheduled_at: day }

// What the two dialogs are handed while closed: one object each, so a closed
// dialog re-rendering does not read as being opened on something new.
const NO_TIME_OFF: TimeOffStart = {}
const NO_SHIFT: ShiftStart = { from: '', days: 7 }
