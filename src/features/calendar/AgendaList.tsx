import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { CalendarOff, Plus } from 'lucide-react'
import type { ScheduledRelease, TimeOff } from '@/lib/api/types'
import { agendaRuns, type AgendaRun } from '@/lib/agenda'
import { formatDay, formatWeekday } from '@/lib/format'
import type { Ghost } from '@/lib/layout'
import { byDate, today, type Day } from '@/lib/month'
import { spanText } from '@/lib/timeOff'
import type { Dragging } from '@/lib/useChipDrag'
import { RowContextMenu } from '@/components/RowMenu'
import { Scroll } from '@/components/Scroll'
import { Button } from '@/components/ui/button'
import { CarriedChip } from '@/features/calendar/CarriedChip'
import { chipActions, chipOf, dayActions, type Chip } from '@/features/calendar/days'
import { landingHint } from '@/features/calendar/LandingLines'
import { PlannedLine, ReleaseLine } from '@/features/calendar/ReleaseLine'
import type { DropTarget } from '@/features/calendar/useCalendarDrag'
import { useLandingVerdict } from '@/features/calendar/useLandingVerdict'
import { useChipListening } from '@/features/calendar/useChipListening'
import { useQuietChip } from '@/features/calendar/useQuietChip'
import { cn } from '@/lib/utils'
import { useKeptScroll } from '@/lib/trail'

interface Props {
  /** The month's own days, in order. */
  days: readonly Day[]
  /** How many times today was asked for: each brings it back to the top. */
  recalled: number
  slots: readonly ScheduledRelease[]
  ghosts?: Map<string, Ghost[]>
  closed: ReadonlyMap<string, TimeOff>
  claimingId: string | null
  onPickDay: (date: string) => void
  onOpenRelease: (releaseId: string) => void
  /** The release's own form, from its menu. */
  onEditRelease: (releaseId: string) => void
  onAddOn: (date: string) => void
  onTimeOff: (date: string, closedBy: TimeOff | null) => void
  onShiftFrom: (date: string) => void
  dragging: Dragging | null
  onGrab: (event: React.PointerEvent, releaseId: string) => void
  over: string | null
  target: (key: string) => DropTarget
}

/**
 * The month as a list (v0.96): each day with something on it under its own
 * heading, every release on it in full, and the days between folded into one
 * line that says how many - or, when they are closed, why.
 *
 * Read top to bottom where the grid is read at a glance. A day's heading is
 * where a release lands, by a click while one is picked or by letting go of a
 * carried one; the folded lines are not - a drop on "4 days with nothing
 * planned" would have to guess which of the four was meant.
 */
export function AgendaList({
  days,
  recalled,
  slots,
  ghosts,
  closed,
  claimingId,
  onPickDay,
  onOpenRelease,
  onEditRelease,
  onAddOn,
  onTimeOff,
  onShiftFrom,
  dragging,
  onGrab,
  over,
  target,
}: Props) {
  const { t } = useTranslation()
  // Its place is kept on the entry of the history (v0.194).
  const now = today()
  const quietOf = useQuietChip(slots)
  const listenTo = useChipListening(slots)
  const kept = useKeptScroll('calendar.agenda', {
    // A month come to is read from today, when it holds today (v0.236): it
    // opened on the 1st, and on the 19th everything still ahead was two
    // thousand pixels below the window. Any other month from its top.
    of: `${days[0]?.date ?? ''} ${recalled}`,
    start: (box) => box.querySelector<HTMLElement>(`[data-day="${now}"]`),
  })
  const onDays = byDate(slots, (slot) => slot.scheduled_at)
  const claiming = claimingId !== null
  const carrying = dragging !== null
  const carried = slots.find((slot) => slot.id === dragging?.id)

  const moving = dragging?.id ?? claimingId
  const onDay = over !== null && days.some((day) => day.date === over)
  const verdictFor = useLandingVerdict({ moving, over: onDay ? over : null })

  const runs = agendaRuns(
    days.map((day) => day.date),
    (date) => (onDays.get(date)?.length ?? 0) > 0 || (ghosts?.get(date)?.length ?? 0) > 0,
    closed,
    now,
  )

  // The chip a right click landed on, read before the day's menu opens.
  const [menuChip, setMenuChip] = useState<Chip>(null)
  const actionsFor = (date: string, span: TimeOff | null) => [
    // The agenda draws no planned slots, so a chip here is a release.
    ...chipActions(t, menuChip, {
      editRelease: onEditRelease,
      editPlan: () => {},
      quiet: quietOf,
      listen: listenTo,
    }),
    ...dayActions(t, span, {
      add: () => onAddOn(date),
      timeOff: () => onTimeOff(date, span),
      shift: () => onShiftFrom(date),
    }),
  ]

  const dayGroup = (run: Extract<AgendaRun, { kind: 'day' }>) => {
    const hint = over === run.date ? landingHint(run.date, now, verdictFor(run.date)) : undefined
    const releases = onDays.get(run.date) ?? []
    const planned = ghosts?.get(run.date) ?? []
    const isToday = run.date === now

    return (
      <RowContextMenu
        key={run.date}
        actions={actionsFor(run.date, run.closed)}
        render={
          <section
            // Where a carried release lands, read back on release.
            data-day={run.date}
            onContextMenuCapture={(event) => setMenuChip(chipOf(event.target))}
            aria-label={formatWeekday(run.date)}
            onClick={claiming ? () => onPickDay(run.date) : undefined}
            onPointerEnter={claiming || carrying ? target(run.date).onPointerEnter : undefined}
            onPointerLeave={claiming || carrying ? target(run.date).onPointerLeave : undefined}
            className={cn(
              'group flex flex-col gap-1 rounded-md border border-line px-2 py-1.5 transition-colors',
              claiming && 'cursor-pointer hover:bg-soft',
              over === run.date && 'bg-accent-soft forced-selected',
            )}
          />
        }
      >
        <header className="flex items-center gap-2">
          <span
            className={cn(
              'rounded-xs px-1 text-xs font-semibold tabular-nums',
              isToday ? 'bg-accent text-on-accent forced-selected' : 'text-dim',
            )}
          >
            {formatWeekday(run.date)}
          </span>
          {isToday && <span className="text-2xs text-faint">{t('calendar.today')}</span>}
          {run.closed !== null && (
            <span className="flex min-w-0 items-center gap-1 text-xs text-faint">
              <CalendarOff aria-hidden className="size-3.5 shrink-0" />
              <span className="truncate">{run.closed.label}</span>
            </span>
          )}
          <Button
            variant="icon"
            size="icon-xs"
            title={t('calendar.addOnDay')}
            aria-label={t('calendar.addOnDay')}
            onClick={(event) => {
              event.stopPropagation()
              onAddOn(run.date)
            }}
            className="ml-auto opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
          >
            <Plus aria-hidden />
          </Button>
        </header>

        {(releases.length > 0 || planned.length > 0) && (
          // Lines stand edge to edge: each is the pitch of a pointer target,
          // its chip drawn inside it.
          <div className="flex flex-col">
            {releases.map((slot) => (
              <ReleaseLine
                key={slot.id}
                slot={slot}
                date={run.date}
                now={now}
                // The agenda scrolls, so a release on it is not held to the
                // month's line: tall enough for its cover to be looked at.
                tall="row"
                dragging={dragging?.id === slot.id}
                onGrab={(event) => onGrab(event, slot.id)}
                onOpen={() => onOpenRelease(slot.id)}
              />
            ))}
            {planned.map((ghost) => (
              <PlannedLine key={`plan-${ghost.releaseId}`} ghost={ghost} tall="row" />
            ))}
          </div>
        )}

        {hint !== undefined && <p className="text-2xs leading-tight text-dim">{hint}</p>}
      </RowContextMenu>
    )
  }

  const gapLine = (run: Extract<AgendaRun, { kind: 'gap' }>) => {
    const when = spanText({ starts_on: run.from, ends_on: run.to }, (day) => formatDay(day))
    return (
      <RowContextMenu
        key={run.from}
        actions={actionsFor(run.from, run.closed)}
        render={
          <div
            className={cn(
              'flex items-center gap-2 px-2 py-0.5 text-xs text-faint',
              run.closed !== null && 'rounded-md bg-softer',
            )}
          />
        }
      >
        {run.closed !== null && <CalendarOff aria-hidden className="size-3.5 shrink-0" />}
        <span className="truncate">
          {run.closed !== null
            ? t('agenda.closed', { title: run.closed.label, when })
            : t('agenda.gap', { count: run.days, when })}
        </span>
      </RowContextMenu>
    )
  }

  return (
    <div
      // A work opened from a release walks this list (v0.196).
      data-list="calendar"
      className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden ring-in rounded-lg border border-line bg-raise"
    >
      <Scroll
        label={t('agenda.label')}
        viewportRef={kept}
        className="min-h-0 flex-1"
        contentClassName="flex flex-col gap-1.5 p-2"
      >
        {runs.map((run) => (run.kind === 'day' ? dayGroup(run) : gapLine(run)))}
      </Scroll>
      {dragging !== null && carried !== undefined && (
        <CarriedChip dragging={dragging} slot={carried} now={now} />
      )}
    </div>
  )
}
