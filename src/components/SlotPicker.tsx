import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ChevronDown, ChevronLeft, ChevronRight } from 'lucide-react'
import { coverStyle } from '@/lib/cover'
import { formatMonth, formatWeekday } from '@/lib/format'
import { mondayFirst, monthGrid, monthKey, monthOf, shiftMonth, today } from '@/lib/month'
import { queries } from '@/lib/query/queries'
import { closedDays } from '@/lib/timeOff'
import { useCovers } from '@/lib/useCovers'
import { useTakenDays, type Taken } from '@/lib/useTakenDays'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { keyStep, weekdayNames } from '@/components/ui/calendar-math'
import { PopoverPopup } from '@/components/ui/popover'
import { DayField, type DayFieldProps } from '@/components/DatePicker'
import { MonthPicker } from '@/components/MonthPicker'

/**
 * The day something goes out on (v0.246): the date picker, with a month that
 * shows which of its days are taken and by what.
 *
 * A day was picked blind. The month under "Slot date" was bare numbers, and
 * whether the 14th was free was known only to the calendar - so a release was
 * booked by leaving the work for it, remembering a day and coming back.
 *
 * `except` is the release, or the plan, the day is picked for: it stands on
 * its own day without being in its way.
 */
export function SlotPicker({
  onChange,
  except,
  ...field
}: DayFieldProps & {
  except?: string
}) {
  const grid = useRef<HTMLDivElement>(null)
  return (
    <DayField {...field}>
      {(close) => (
        <PopoverPopup
          arrow={false}
          className="w-auto p-3"
          // On the day chosen rather than on the arrow that turns the month:
          // choosing another is what it was opened for.
          initialFocus={() => grid.current?.querySelector<HTMLElement>('[tabindex="0"]') ?? true}
        >
          <SlotMonth
            value={field.value}
            except={except}
            label={field['aria-label'] ?? field.placeholder}
            gridRef={grid}
            onPick={(day) => {
              onChange(day)
              close()
            }}
          />
        </PopoverPopup>
      )}
    </DayField>
  )
}

/** The first day of the week: Monday, as on every grid of days here. */
const MONDAY = 1
/** How many covers a day shows before it counts the rest. */
const TILES = 4
/** How many lines the foot has for what a day holds. */
const LINES = 3

/**
 * What the popup holds, drawn anew each time it opens, on the chosen month.
 *
 * A day is as big as a cover needs to be told by. The covers of what stands on
 * it are its ground, its number is in the corner, and the foot says in words
 * what the day under the pointer, or under the keyboard, holds. The covers are
 * for the eye; whoever cannot see them has the same words in the day's name.
 */
function SlotMonth({
  value,
  except,
  label,
  gridRef,
  onPick,
}: {
  value: string
  except: string | undefined
  label: string | undefined
  gridRef: RefObject<HTMLDivElement | null>
  onPick: (day: string) => void
}) {
  const { t, i18n } = useTranslation()
  const now = today()
  const taken = useTakenDays(except)
  const covers = useCovers(48)
  const timeOff = useQuery(queries.timeOff())

  // The day the keyboard is on, and the month shown, which is its month.
  const [at, setAt] = useState(value === '' ? now : value)
  const month = monthOf(at)
  // The day under the pointer, which the foot is about while there is one.
  const [pointed, setPointed] = useState<string | null>(null)
  const days = monthGrid(month)
  const closed = closedDays(
    timeOff.data ?? [],
    days.map((day) => day.date),
  )

  const refocus = useRef(false)
  useEffect(() => {
    if (!refocus.current) return
    refocus.current = false
    gridRef.current?.querySelector<HTMLElement>(`[data-day="${at}"]`)?.focus()
  })

  const turn = (by: number) => setAt(`${monthKey(shiftMonth(month, by))}-01`)
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return
    const next = keyStep(event.key, at, MONDAY)
    if (next === undefined) return
    event.preventDefault()
    refocus.current = true
    setPointed(null)
    setAt(next)
  }

  const said = pointed ?? at
  const counts = new Map<string, number>()
  for (const [day, held] of taken) {
    const key = day.slice(0, 7)
    counts.set(key, (counts.get(key) ?? 0) + held.length)
  }

  return (
    <div className="flex w-84 flex-col gap-2 select-none">
      <div className="flex items-center justify-between gap-1">
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('calendar.previousMonth')}
          title={t('calendar.previousMonth')}
          onClick={() => turn(-1)}
        >
          <ChevronLeft aria-hidden />
        </Button>
        <MonthPicker
          value={monthKey(month)}
          counts={counts}
          onPick={(picked) => setAt(`${picked}-01`)}
          trigger={
            <Button variant="icon" size="sm" className="text-text first-letter:uppercase">
              <span aria-live="polite" className="first-letter:uppercase">
                {formatMonth(month.year, month.month)}
              </span>
              <ChevronDown aria-hidden className="text-faint" />
            </Button>
          }
        />
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('calendar.nextMonth')}
          title={t('calendar.nextMonth')}
          onClick={() => turn(1)}
        >
          <ChevronRight aria-hidden />
        </Button>
      </div>

      <div
        ref={gridRef}
        role="grid"
        aria-label={label}
        onKeyDown={onKeyDown}
        onPointerLeave={() => setPointed(null)}
      >
        <div role="row" className="mb-1 grid grid-cols-7">
          {weekdayNames(mondayFirst(i18n.language), MONDAY).map((name) => (
            <div key={name} role="columnheader" className="caption py-0.5 text-center">
              {name}
            </div>
          ))}
        </div>
        {Array.from({ length: days.length / 7 }, (_, week) =>
          days.slice(week * 7, week * 7 + 7),
        ).map((week) => (
          <div key={week[0]?.date} role="row" className="grid grid-cols-7">
            {week.map(({ date, inMonth }) => (
              <div
                key={date}
                role="gridcell"
                aria-selected={date === value || undefined}
                className="p-px"
                onPointerEnter={() => setPointed(date)}
              >
                <SlotDay
                  date={date}
                  held={taken.get(date) ?? []}
                  covers={covers}
                  closedBy={closed.get(date)?.label}
                  inMonth={inMonth}
                  chosen={date === value}
                  isToday={date === now}
                  cursor={date === at}
                  onPick={() => onPick(date)}
                />
              </div>
            ))}
          </div>
        ))}
      </div>

      <DayHolds
        date={said}
        held={taken.get(said) ?? []}
        covers={covers}
        closedBy={closed.get(said)?.label}
      />
    </div>
  )
}

/** One day: its number, and the covers of what stands on it as its ground. */
function SlotDay({
  date,
  held,
  covers,
  closedBy,
  inMonth,
  chosen,
  isToday,
  cursor,
  onPick,
}: {
  date: string
  held: readonly Taken[]
  covers: ReadonlyMap<string, string>
  closedBy: string | undefined
  inMonth: boolean
  chosen: boolean
  isToday: boolean
  cursor: boolean
  onPick: () => void
}) {
  const { t } = useTranslation()
  const tiles = held.length > TILES ? held.slice(0, TILES - 1) : held
  const full = held.length > 0
  const name = [
    formatWeekday(date),
    ...(closedBy === undefined ? [] : [closedBy]),
    ...held.map((one) => one.title),
  ].join(', ')

  return (
    <Button
      variant="icon"
      data-day={date}
      data-taken={full ? '' : undefined}
      tabIndex={cursor ? 0 : -1}
      aria-label={name}
      aria-current={isToday ? 'date' : undefined}
      onClick={onPick}
      className={cn(
        'relative h-11 w-full overflow-hidden rounded-md p-0 text-sm font-normal tabular-nums',
        inMonth ? 'text-text' : 'text-faint',
        chosen && 'inset-ring-2 inset-ring-accent forced-selected',
        chosen && !full && 'bg-accent font-medium text-on-accent',
        isToday && !chosen && !full && 'font-semibold text-accent-2 forced-edge',
      )}
      // A closed day is hatched as the calendar hatches it, and can be picked
      // as it can be there: by hand, knowing.
      style={closedBy === undefined || full || chosen ? undefined : { backgroundImage: HATCH }}
    >
      {full && (
        <span
          aria-hidden
          className={cn(
            'absolute inset-0 grid gap-px',
            chosen && 'inset-0.5',
            held.length > 1 && 'grid-cols-2',
            held.length > 2 && 'grid-rows-2',
          )}
        >
          {tiles.map((one, index) => (
            <span
              key={one.id}
              // Three make a square of four with the first one tall.
              className={cn(held.length === 3 && index === 0 && 'row-span-2')}
              style={coverStyle(one.workId, covers.get(one.workId))}
            />
          ))}
          {held.length > TILES && (
            <span className="flex items-center justify-center bg-raise text-2xs text-text">
              {t('slots.more', { count: held.length - tiles.length })}
            </span>
          )}
        </span>
      )}
      <span
        className={cn(
          full &&
            'absolute top-0.5 left-0.5 rounded-xs bg-raise px-1 text-2xs leading-4 font-medium text-text',
          full && chosen && 'top-1 left-1 bg-accent text-on-accent',
          full && isToday && !chosen && 'font-semibold text-accent-2',
        )}
      >
        {Number(date.slice(8))}
      </span>
    </Button>
  )
}

/** The calendar's own hatch, for a day closed by time off. */
const HATCH = 'repeating-linear-gradient(135deg, var(--line-2) 0 1px, transparent 1px 7px)'

/**
 * What the day pointed at holds, in words, in a box that keeps its height: a
 * month that grew and shrank under the pointer would move the day away from
 * it. Hidden from a reader, who has heard it as the day's own name.
 */
function DayHolds({
  date,
  held,
  covers,
  closedBy,
}: {
  date: string
  held: readonly Taken[]
  covers: ReadonlyMap<string, string>
  closedBy: string | undefined
}) {
  const { t } = useTranslation()
  const lines = held.length > LINES ? held.slice(0, LINES - 1) : held
  return (
    <div
      aria-hidden
      data-day-holds
      className="flex h-21 flex-col gap-0.5 border-t border-line pt-2"
    >
      <p className="flex min-w-0 gap-1.5 text-xs">
        <span className="shrink-0 font-semibold">{formatWeekday(date)}</span>
        {closedBy !== undefined && <span className="truncate text-faint">{closedBy}</span>}
        {held.length === 0 && closedBy === undefined && (
          <span className="text-faint">{t('slots.free')}</span>
        )}
      </p>
      {lines.map((one) => (
        <p key={one.id} className="flex min-w-0 items-center gap-1.5 text-xs">
          <span
            className="h-4 w-7 shrink-0 rounded-xs"
            style={coverStyle(one.workId, covers.get(one.workId))}
          />
          <span className="min-w-0 truncate">{one.title}</span>
          <span className="ml-auto shrink-0 text-faint">
            {[one.planned ? t('slots.planned') : '', one.what, one.time ?? '']
              .filter((part) => part !== '')
              .join(' · ')}
          </span>
        </p>
      ))}
      {held.length > lines.length && (
        <p className="text-xs text-faint">
          {t('overview.more', { count: held.length - lines.length })}
        </p>
      )}
    </div>
  )
}
