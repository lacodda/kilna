import { deleteWorkPlan, planWork, updateWorkPlan } from '@/lib/api/workPlans'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import {
  applyLayout,
  applyShift,
  createRelease,
  generateReleaseFieldsBatch,
  markReleased,
  pinRange,
  planLayout,
  planShift,
  scheduleRelease,
  unscheduleRelease,
} from '@/lib/api/releases'
import type { Landing } from '@/lib/api/releases'
import type { Move, NewRelease, Placement, RepeatFinding, ShiftPlan } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { formatDay } from '@/lib/format'
import { today } from '@/lib/month'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { landingWarning } from '@/lib/repeats'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel } from '@/lib/useProfile'
import { useWeekSweep } from '@/lib/weekSweep'

/**
 * Both sides of this screen move together: taking a slot removes something
 * from the queue, returning one puts it back - what every one of these writes
 * disturbs. And the guard of repeats (ADR 0054), which reads the days songs
 * go out on: a release moved out of a song's window turns its red to orange.
 */
const REFRESHED = [keys.calendar, keys.releaseQueue, keys.releases, keys.register] as const

interface Options {
  /** The calendar changed: a previewed plan is now a picture of the past. */
  onChanged: () => void
  /** The auto-layout came back with a plan to approve. */
  onPlanned: (placements: Placement[]) => void
  /** A shift came back with the moves to approve. */
  onShiftPlanned: (plan: ShiftPlan, from: string, days: number) => void
  /** A queued release was given a date. */
  onClaimed: () => void
  /** A work chosen for a day went onto it. */
  onDayFilled: () => void
}

/** A mark: the day, the link and, when it went out elsewhere, the door. */
interface Marked {
  id: string
  url: string | null
  at: string | null
  kind: string | null
}

/** A work on a day as a planned slot, and the name to say it by. */
interface Planned {
  workId: string
  date: string
  title: string
}

/**
 * Every write the calendar makes.
 *
 * Held apart from the screen that draws them because they are the one part of
 * it that is not layout: the writes, each refreshing both sides and each
 * settling the same way. The screen hands in what its own state does when
 * one lands. Editing a booking is not among them: the release's dialog saves
 * its own form (`ReleaseEditor`), the one the Releases tab saves too.
 */
export function useCalendarActions({
  onChanged,
  onPlanned,
  onShiftPlanned,
  onClaimed,
  onDayFilled,
}: Options) {
  const { t } = useTranslation()
  const client = useQueryClient()

  // What settling still does beyond the plain refresh: clear the preview, and
  // warn about the week ahead before the journal is read again. Displacing a
  // release writes the one warning that lights the bell, and a change that put
  // something unready inside the coming week warns right away rather than at
  // the next startup - but only once the sweep itself has written it, which is
  // later than the hook's own immediate refresh of the journal. So the feed is
  // asked again once the sweep is done, and holds the warning that arrived too
  // late for the first read.
  // The release this change put onto tomorrow, unready, is said here as the
  // shell's sweep would say it - the line is written once, and the next sweep
  // would find it written (v0.107).
  const sweepWeek = useWeekSweep()
  const settle = () => {
    onChanged()
    sweepWeek()
      .catch(() => undefined)
      .finally(() => {
        void client.invalidateQueries({ queryKey: keys.journal })
      })
  }

  /**
   * What a release repeats on `date` (ADR 0054), for the line that says it
   * landed: the dry run the month ran while the chip hovered the day, read
   * from the cache when it is that fresh. Asked after the date is written,
   * never before (v0.111): the backend answers one question at a time, and a
   * write that waited for this one waited for every day the chip had crossed
   * as well. What a song repeats near a day does not depend on whether its
   * own release already stands there, so the answer is the same either side
   * of the write. A day it could not be asked about is landed on without a
   * word.
   */
  const repeatsOn = async (landing: Landing, date: string): Promise<RepeatFinding[]> => {
    try {
      const preview = await client.fetchQuery({
        ...queries.slotPreview(landing, date),
        staleTime: 5_000,
      })
      return preview.repeats
    } catch {
      return []
    }
  }

  /** A release placed: which one and on what day, with the way back (v0.232)
   *  - until then "Slot claimed." named neither, and read as a refusal. When
   *  it repeats a song out or booked near that day, the line warns, naming the
   *  word, the song and its day. It is placed either way; the guard warns and
   *  does not refuse. `named` is the title where the log gives none: a planned
   *  slot's change is the slot's, not its work's. */
  const landed = (key: string, date: string, repeats: readonly RepeatFinding[], named = '') =>
    announceEdited({
      client,
      message: (about) => {
        const title = about === '' ? named : about
        return title === '' ? t('toast.releaseSaved') : t(key, { title, date: formatDay(date) })
      },
      refresh: [],
      warning: landingWarning(repeats) ?? undefined,
    })

  const claim = useAppMutation({
    mutationFn: async ({ id, date }: { id: string; date: string }) => {
      await scheduleRelease(id, date)
      return repeatsOn({ release: id }, date)
    },
    failure: 'toast.releaseSaveFailed',
    refresh: REFRESHED,
    onSuccess: (repeats, { date }) => {
      onClaimed()
      settle()
      landed('toast.releaseScheduled', date, repeats)
    },
  })

  // A work chosen for a day, booked in one step: the release is made already
  // holding its date, rather than being made and then dragged out of the
  // queue onto the day it was asked for a moment ago. What its song repeats
  // there is said with the line that it landed, as a moved chip's is - until
  // v0.111 a work booked from a day's `+` or carried from the pane landed
  // without a word about it.
  const fillDay = useAppMutation({
    mutationFn: async (release: NewRelease) => {
      const { id } = await createRelease(release)
      const repeats =
        release.scheduled_at == null
          ? []
          : await repeatsOn({ work: release.work_id }, release.scheduled_at)
      return { id, repeats }
    },
    failure: 'toast.releaseSaveFailed',
    refresh: REFRESHED,
    onSuccess: ({ repeats }, { scheduled_at: date }) => {
      onDayFilled()
      settle()
      landed('toast.releaseScheduled', date ?? '', repeats)
    },
  })

  // A work whose kind goes out nowhere itself - a song - is planned on the
  // day (v0.138, FR-11): a slot, not a release; what its song repeats there
  // is said as a booking's is.
  const planDay = useAppMutation({
    mutationFn: async ({ workId, date }: Planned) => {
      await planWork({ work_id: workId, scheduled_at: date })
      return repeatsOn({ work: workId }, date)
    },
    failure: 'toast.releaseSaveFailed',
    refresh: [...REFRESHED, keys.workPlans],
    onSuccess: (repeats, { date, title }) => {
      onDayFilled()
      settle()
      landed('workPlan.planned', date, repeats, title)
    },
  })

  // A slot carried to another day, as a release is (v0.237).
  const movePlan = useAppMutation({
    mutationFn: async ({ id, workId, date }: Planned & { id: string }) => {
      await updateWorkPlan(id, { scheduled_at: date })
      return repeatsOn({ work: workId }, date)
    },
    failure: 'toast.releaseSaveFailed',
    refresh: [...REFRESHED, keys.workPlans],
    onSuccess: (repeats, { date, title }) => {
      settle()
      landed('toast.releaseMoved', date, repeats, title)
    },
  })

  // The slot goes and the work stays: from the slot's own form, and from a
  // slot let go over the queue, where a release would go back to waiting.
  const removePlan = useAppMutation({
    mutationFn: deleteWorkPlan,
    failure: 'toast.releaseSaveFailed',
    refresh: [...REFRESHED, keys.workPlans, keys.catalogue, keys.works],
    onSuccess: () => {
      settle()
      announceEdited({ client, message: t('workPlan.removed'), refresh: [] })
    },
  })

  const release = useAppMutation({
    mutationFn: ({ id, url, at, kind }: Marked) => markReleased(id, url, at, kind),
    failure: 'toast.releaseSaveFailed',
    refresh: REFRESHED,
    onSuccess: () => {
      settle()
      announceEdited({ client, message: t('toast.releaseReleased'), refresh: [] })
    },
  })

  // The same call the queue uses. Until v0.44 dragging went through a contest
  // and a weaker release could be evicted by the drop; now a day holds what is
  // put on it, so moving a chip is the plainest thing on the screen - a date
  // is written, and nothing else happens. What it repeats there is said with
  // the toast (ADR 0054); it refuses nothing, and the write does not wait
  // for it (`repeatsOn`).
  const move = useAppMutation({
    mutationFn: async ({ id, date }: { id: string; date: string }) => {
      await scheduleRelease(id, date)
      return repeatsOn({ release: id }, date)
    },
    failure: 'toast.releaseSaveFailed',
    refresh: REFRESHED,
    onSuccess: (repeats, { date }) => {
      settle()
      landed('toast.releaseMoved', date, repeats)
    },
  })

  const unschedule = useAppMutation({
    mutationFn: unscheduleRelease,
    failure: 'toast.releaseSaveFailed',
    refresh: REFRESHED,
    onSuccess: () => {
      settle()
      announceEdited({
        client,
        message: (title) =>
          title === '' ? t('toast.releaseSaved') : t('toast.releaseUnscheduled', { title }),
        refresh: [],
      })
    },
  })

  // The plan moves nothing; it is a picture to approve.
  const preview = useAppMutation({
    mutationFn: () => planLayout(today()),
    failure: 'toast.layoutFailed',
    onSuccess: onPlanned,
  })

  // What the month's releases go out as, written in one pass. The point is a
  // week of the calendar: someone who planned six videos writes their
  // metadata together or not at all.
  const fillFields = useAppMutation({
    mutationFn: (ids: string[]) => generateReleaseFieldsBatch(ids),
    failure: 'calendar.fields.failed',
    refresh: [keys.releases],
    onSuccess: (outcome) => {
      if (outcome.filled > 0) {
        say.ok(t('calendar.fields.done', { count: outcome.filled }))
      } else {
        say.ok(t('calendar.fields.doneNone'))
      }
      say.skipped(outcome.skipped)
      // One line per refusal, because each is a different work waiting on a
      // different thing, and a single line holding six of them is read by
      // nobody.
      for (const refusal of outcome.refused) {
        say.warn(
          t('calendar.fields.refusedRow', {
            title: refusal.workTitle,
            // A shipped profile names its fields in both languages.
            label: sayLabel(refusal.label),
            reason: refusal.reason,
          }),
        )
      }
    },
  })

  // A booked plan is one step back since v0.96, so the line that says it
  // landed offers the step.
  const book = useAppMutation({
    mutationFn: (placements: Placement[]) => applyLayout(placements),
    refresh: REFRESHED,
    onSuccess: () => {
      settle()
      announceEdited({ client, message: t('toast.layoutApplied'), refresh: REFRESHED })
    },
    // A stale plan is refused whole; the refetch shows what the calendar
    // actually holds now, and the person previews again from that. `refresh`
    // only runs on success, so the same areas are invalidated by hand here.
    onError: (cause) => {
      for (const key of REFRESHED) void client.invalidateQueries({ queryKey: key })
      settle()
      say.failedTo(t('toast.layoutFailed'), cause)
    },
  })

  // A shift moves nothing either: the moves come back to be drawn and
  // approved, as a layout's placements do.
  const previewShift = useAppMutation({
    mutationFn: ({ from, days }: { from: string; days: number }) =>
      planShift(from, days, today()).then((plan) => ({ plan, from, days })),
    failure: 'shift.failed',
    onSuccess: ({ plan, from, days }) => onShiftPlanned(plan, from, days),
  })

  const shift = useAppMutation({
    mutationFn: (moves: Move[]) => applyShift(moves),
    refresh: REFRESHED,
    onSuccess: (moved) => {
      settle()
      announceEdited({
        client,
        message: t('shift.done', { count: moved }),
        refresh: REFRESHED,
      })
    },
    // Refused whole when the calendar moved since the preview, as a stale
    // layout is: the refetch shows what it holds now.
    onError: (cause) => {
      for (const key of REFRESHED) void client.invalidateQueries({ queryKey: key })
      settle()
      say.failedTo(t('shift.failed'), cause)
    },
  })

  // A week or a month of dates kept, or freed, in one gesture. Nothing to
  // change is said as such rather than as a change of nothing.
  const pinPeriod = useAppMutation({
    mutationFn: ({ from, to, pinned }: { from: string; to: string; pinned: boolean }) =>
      pinRange(from, to, pinned).then((count) => ({ count, pinned })),
    failure: 'toast.releaseSaveFailed',
    refresh: REFRESHED,
    onSuccess: ({ count, pinned }) => {
      onChanged()
      if (count === 0) {
        say.info(t(pinned ? 'calendar.pinnedNone' : 'calendar.unpinnedNone'))
        return
      }
      announceEdited({
        client,
        message: t(pinned ? 'calendar.pinnedPeriod' : 'calendar.unpinnedPeriod', { count }),
        refresh: REFRESHED,
      })
    },
  })

  return {
    settle,
    claim,
    fillDay,
    planDay,
    movePlan,
    removePlan,
    release,
    move,
    unschedule,
    preview,
    fillFields,
    book,
    previewShift,
    shift,
    pinPeriod,
  }
}

export type CalendarActions = ReturnType<typeof useCalendarActions>
