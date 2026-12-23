import { useMemo, useState, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { CalendarOff } from 'lucide-react'
import type { ScheduledRelease, TimeOff } from '@/lib/api/types'
import type { Ghost } from '@/lib/layout'
import { RIBBON_WEEKS } from '@/lib/calendarPeriod'
import { formatMonthWord, formatWeekday } from '@/lib/format'
import { splitTitles } from '@/lib/splitTitles'
import { byDate, mondayFirst, monthOf, today } from '@/lib/month'
import type { Dragging } from '@/lib/useChipDrag'
import { cn } from '@/lib/utils'
import { RowContextMenu } from '@/components/RowMenu'
import { BigCalendar, dayOf } from '@/components/ui/big-calendar'
import { CarriedChip } from '@/features/calendar/CarriedChip'
import { WeekDay } from '@/features/calendar/DayCard'
import { landingHint } from '@/features/calendar/LandingLines'
import { PlannedLine, ReleaseLine, tallIn, WorkPlanLine } from '@/features/calendar/ReleaseLine'
import type { PlanShown } from '@/features/calendar/WorkPlanEditor'
import { QUEUE, carryPlan, type DaysTarget } from '@/features/calendar/useCalendarDrag'
import { useDayRoom } from '@/features/calendar/useDayRoom'
import { useLandingVerdict } from '@/features/calendar/useLandingVerdict'
import { useChipListening } from '@/features/calendar/useChipListening'
import { useQuietChip } from '@/features/calendar/useQuietChip'
import { useWheelTurns } from '@/features/calendar/useWheelTurns'
import { chipActions, chipOf, dayActions, type Chip } from '@/features/calendar/days'

interface Props {
  /** What the grid draws: the anchor's month, or its week. */
  view: 'month' | 'week'
  /** Any day of the month, or of the week, to draw. */
  anchor: string
  /** The keyboard walked off the grid: a day of the month or week it reached. */
  onAnchorChange: (date: string) => void
  /** The Monday a ribbon of weeks starts on (v1.0), in place of the month. */
  ribbon?: string
  /** The wheel turned over the grid: a step back or on. */
  onTurn: (step: -1 | 1) => void
  slots: readonly ScheduledRelease[]
  /** The planned slots of works by day (v0.138), and whether each is due. */
  plans?: ReadonlyMap<string, { shown: PlanShown; due: boolean }[]>
  onOpenPlan?: (shown: PlanShown) => void
  /** The planned slot's own form, from its menu. */
  onEditPlan?: (shown: PlanShown) => void
  /** The closed days among them, with the span that closes each. */
  closed: ReadonlyMap<string, TimeOff>
  /** An auto-layout preview by day: where the queue would land, booked by
      nothing yet. Drawn as dashed lines among the real ones. */
  ghosts?: Map<string, Ghost[]>
  /** The queued release waiting for a date, if any; pressing a day takes it. */
  claimingId: string | null
  onPickDay: (date: string) => void
  onOpenRelease: (releaseId: string) => void
  /** The release's own form, from its menu. */
  onEditRelease: (releaseId: string) => void
  /** Add a work that goes out on this day: the `+` a day shows under the
   * pointer, and the first entry in its right-click menu. */
  onAddOn: (date: string) => void
  /** Close the day, or edit the span that closes it. */
  onTimeOff: (date: string, closedBy: TimeOff | null) => void
  /** Shift everything planned from the day on. */
  onShiftFrom: (date: string) => void
  /** The grid's edges, for the carried line to turn it (`useCalendarDrag`). */
  gridRef: RefObject<HTMLDivElement | null>
  dragging: Dragging | null
  onGrab: (event: React.PointerEvent, releaseId: string) => void
  /** The day, or the queue, under the pointer. */
  over: string | null
  /** The handlers that find the day under a carried line or a pick. */
  pointer: DaysTarget
}

/**
 * The month and the week: dowel's BigCalendar, with kilna's releases on its
 * days.
 *
 * The grid holds the window's height: its weeks share it and a day never
 * grows past its share, so the screen under it cannot scroll. What a day has
 * no room for folds into a count that opens the day in place; the grid is one
 * tab stop, and the arrows walk its days (ADR 0038, dowel's BigCalendar).
 *
 * The question a release plan is read for is "is that week empty", and the
 * month answers it. Weeks start on Monday in every language: a release plan
 * is read in working weeks (`mondayFirst`). The week is the same grid cut to
 * one row, each day the whole height of the box - everything a busy Friday
 * holds. Until dowel 1.0 drew a week, kilna kept a row of days of its own for
 * it, a second copy of the fold, the hatch and the landing verdict.
 *
 * What kilna adds to dowel's month is its own: a closed day, hatched and named
 * in its first line (v0.96); the plan of the auto-layout as dashed lines; the
 * right-click menu of a day; and what landing on a day would mean, said at its
 * foot while something is carried over it.
 */
export function DayGrid({
  plans,
  onOpenPlan,
  onEditPlan,
  view,
  anchor,
  onAnchorChange,
  ribbon,
  onTurn,
  slots,
  closed,
  ghosts,
  claimingId,
  onPickDay,
  onOpenRelease,
  onEditRelease,
  onAddOn,
  onTimeOff,
  onShiftFrom,
  gridRef,
  dragging,
  onGrab,
  over,
  pointer,
}: Props) {
  const { t, i18n } = useTranslation()
  // The day a right click landed on, for the menu it opens.
  const [menuDay, setMenuDay] = useState<string | null>(null)
  const [menuChip, setMenuChip] = useState<Chip>(null)

  const onDays = byDate(slots, (slot) => slot.scheduled_at)
  // A day of the month is too narrow for a title whole, and a song, its clip
  // and its short begin alike: each keeps what tells it apart (v0.204). A
  // week's day says them whole, over as many lines as they take.
  const week = view === 'week'
  const split = useMemo(
    () =>
      splitTitles([
        ...slots.map((slot) => slot.work_title),
        ...[...(plans?.values() ?? [])].flat().map(({ shown }) => shown.title),
      ]),
    [slots, plans],
  )
  const room = useDayRoom(gridRef, `${view} ${ribbon ?? anchor}`)
  useWheelTurns(gridRef, onTurn, ribbon === undefined ? MONTH_PAUSE : WEEK_PAUSE)
  const now = today()
  const claiming = claimingId !== null
  const carried = slots.find((slot) => slot.id === dragging?.id)

  // What the day under the pointer already holds, what the release would
  // repeat there (ADR 0054) and whether the day is closed - each a warning
  // before it lands, never a refusal (`useLandingVerdict`).
  const moving = dragging?.id ?? claimingId
  const onDay = over !== null && over !== QUEUE
  const verdictFor = useLandingVerdict({ moving, over: onDay ? over : null })
  const verdict = onDay ? verdictFor(over) : null
  const live = claiming || dragging !== null

  const renderDay = (date: string) => {
    const span = closed.get(date)
    // A ribbon has no edge between its months, so each says where it starts.
    const opens = ribbon !== undefined && date.endsWith('-01') ? monthOf(date) : null
    const held = [onDays, plans, ghosts].reduce((sum, on) => sum + (on?.get(date)?.length ?? 0), 0)
    // As tall as the day has room for (v0.237, v0.246): its picture large and
    // its name whole on a quiet day, two lines on a fuller one. The grid still
    // counts lines of one, and folds nothing on a day that has the room.
    const tall = week
      ? 'line'
      : tallIn(room - (opens === null ? 0 : MONTH_LINE), held, span !== undefined)
    const items = [
      ...(opens === null
        ? []
        : [
            <div
              key="month"
              className="flex h-6 shrink-0 items-center px-1 text-xs font-semibold text-dim"
            >
              <span className="truncate first-letter:uppercase">
                {formatMonthWord(opens.month)}
              </span>
            </div>,
          ]),
      // Why the day is closed, as its first line: still a day - something can
      // be put on it by hand - but plainly not one the plan meant to fill.
      ...(span === undefined
        ? []
        : [
            <div
              key="closed"
              data-closed
              title={t('timeOff.closedBy', { title: span.label })}
              className="flex h-6 shrink-0 items-center gap-0.5 px-1 text-2xs text-faint"
            >
              <CalendarOff aria-hidden className="size-3 shrink-0" />
              <span className="truncate">{span.label}</span>
            </div>,
          ]),
      // Booked lines first, then the plan's: a booking is a fact, a planned
      // line is the question the bar above the month is asking.
      ...(onDays.get(date) ?? []).map((slot) => (
        <ReleaseLine
          key={slot.id}
          slot={slot}
          date={date}
          now={now}
          dragging={dragging?.id === slot.id}
          onGrab={(event) => onGrab(event, slot.id)}
          onOpen={() => onOpenRelease(slot.id)}
          split={split.get(slot.work_title)}
          tall={tall}
          card={week}
        />
      )),
      ...(plans?.get(date) ?? []).map(({ shown, due }) => (
        <WorkPlanLine
          key={`slot-${shown.plan.id}`}
          shown={shown}
          due={due}
          split={split.get(shown.title)}
          tall={tall}
          card={week}
          dragging={dragging?.id === carryPlan(shown.plan.id, shown.plan.work_id)}
          onGrab={(event) => onGrab(event, carryPlan(shown.plan.id, shown.plan.work_id))}
          onOpen={() => onOpenPlan?.(shown)}
        />
      )),
      ...(ghosts?.get(date) ?? []).map((ghost) => (
        <PlannedLine key={`plan-${ghost.releaseId}`} ghost={ghost} tall={tall} card={week} />
      )),
    ]
    // A week's day is one thing to the grid, which folds lines by counting
    // them: its cards are as tall as they are, and scroll in their column.
    return week && items.length > 0
      ? [
          <WeekDay key="day" label={formatWeekday(date)}>
            {items}
          </WeekDay>,
        ]
      : items
  }

  const quietOf = useQuietChip(slots)
  const listenTo = useChipListening(slots, plans)
  const menuSpan = menuDay === null ? null : (closed.get(menuDay) ?? null)

  return (
    <RowContextMenu
      actions={
        menuDay === null
          ? []
          : [
              ...chipActions(t, menuChip, {
                editRelease: onEditRelease,
                quiet: quietOf,
                listen: listenTo,
                editPlan: (id) => {
                  const shown = [...(plans?.values() ?? [])]
                    .flat()
                    .find((one) => one.shown.plan.id === id)?.shown
                  if (shown !== undefined) onEditPlan?.(shown)
                },
              }),
              ...dayActions(t, menuSpan, {
                add: () => onAddOn(menuDay),
                timeOff: () => onTimeOff(menuDay, menuSpan),
                shift: () => onShiftFrom(menuDay),
              }),
            ]
      }
      render={
        <div
          ref={gridRef}
          // A work opened from a chip walks this list (v0.196).
          data-list="calendar"
          // The day the right click is on, read before the menu opens; off
          // the days - the weekday row - there is nothing to offer.
          onContextMenuCapture={(event) => {
            const day = dayOf(event.target)
            if (day === null) {
              event.preventDefault()
              event.stopPropagation()
            }
            setMenuDay(day)
            setMenuChip(chipOf(event.target))
          }}
          className="flex min-h-0 min-w-0 flex-1 flex-col"
        />
      }
    >
      <BigCalendar
        // One or the other: a month view turned by weeks would be a state
        // nothing can draw, and dowel's props say so.
        {...(week
          ? { week: anchor, onWeekChange: onAnchorChange }
          : ribbon !== undefined
            ? { week: ribbon, weeks: RIBBON_WEEKS, onWeekChange: onAnchorChange }
            : { month: anchor, onMonthChange: onAnchorChange })}
        locale={mondayFirst(i18n.language)}
        renderDay={renderDay}
        moreLabel={(count) => t('calendar.moreOnDay', { count })}
        fewerLabel={t('calendar.showFewer')}
        onAddDay={onAddOn}
        addDayLabel={t('calendar.addOnDay')}
        // Something is waiting for a date: the days become a way to pick one,
        // rather than a picture of what is booked.
        onDaySelect={claiming ? onPickDay : undefined}
        dropTarget={live && onDay ? over : null}
        dropHint={live && onDay ? landingHint(over, now, verdict) : undefined}
        // One pair of handlers for both gestures, the queue's pick and a line
        // in the air. The carried line is `pointer-events: none`, so the day
        // underneath keeps receiving the pointer and lights up as it is
        // crossed.
        onPointerOver={live ? pointer.onPointerOver : undefined}
        onPointerLeave={live ? pointer.onPointerLeave : undefined}
        className={cn('flex-1', CLOSED_DAYS, ribbon !== undefined && EVERY_OTHER_MONTH)}
      />

      {dragging !== null && carried !== undefined && (
        <CarriedChip dragging={dragging} slot={carried} now={now} />
      )}
    </RowContextMenu>
  )
}

/**
 * The ground of a closed day: a fine hatch in the hairline's colour, over
 * whatever ground the day already has - so a closed day of a neighbouring
 * month is still quieter than one of this month. The month draws its days,
 * so a closed one is found by the line that names it.
 */
const CLOSED_DAYS =
  '[&_[data-day]:has([data-closed])]:[background-image:repeating-linear-gradient(135deg,var(--line-2)_0_1px,transparent_1px_7px)]'

/** The line that names a month of the ribbon, in pixels (`h-6`). */
const MONTH_LINE = 24

/** The least time between two turns of the wheel: a month is read before the
 *  next one, a week of the ribbon only slides by. */
const MONTH_PAUSE = 250
const WEEK_PAUSE = 50

/** The ground of every other month of the ribbon, so a month is seen as one
 *  piece where nothing else parts it from the next. */
const EVERY_OTHER_MONTH =
  '[&_[data-day*="-02-"]]:bg-softer [&_[data-day*="-04-"]]:bg-softer [&_[data-day*="-06-"]]:bg-softer [&_[data-day*="-08-"]]:bg-softer [&_[data-day*="-10-"]]:bg-softer [&_[data-day*="-12-"]]:bg-softer'
