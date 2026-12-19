import { useRef, useState, type KeyboardEvent, type ReactElement } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { formatMonth, formatMonthName } from '@/lib/format'
import { monthKey, monthOf, shiftMonth, today, type Month } from '@/lib/month'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Popover, PopoverPopup, PopoverTrigger } from '@/components/ui/popover'

interface Props {
  /** The month chosen: `YYYY-MM`, or any day of it. */
  value: string
  /** Told the month pressed, as `YYYY-MM`. */
  onPick: (month: string) => void
  /** How many things each month holds, by `YYYY-MM`: said under its name, so
   *  a month is found by what is in it as well as by when it was. */
  counts?: ReadonlyMap<string, number>
  /** The button that opens it. */
  trigger: ReactElement
}

/** How many years stand in the row: the chosen one, and two either side. */
const YEARS = 5
const COLUMNS = 4

/**
 * A month of any year, in two presses (v0.236): the years in a row, the
 * months under them.
 *
 * The calendar went back by its arrow, a month a press: March 2024 from
 * December 2026 was thirty-three of them. A period to plan was typed, as
 * `2027-01`. Both are this now.
 *
 * The arrows of the keyboard walk the months and go on into the next year;
 * PageUp and PageDown turn the year.
 */
export function MonthPicker({ value, onPick, counts, trigger }: Props) {
  const [open, setOpen] = useState(false)
  const grid = useRef<HTMLDivElement>(null)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger render={trigger} />
      <PopoverPopup
        size="md"
        align="start"
        arrow={false}
        className="p-2.5"
        // On the chosen month rather than on the first button: choosing
        // another is what it was opened for.
        initialFocus={() => grid.current?.querySelector<HTMLElement>('[tabindex="0"]') ?? true}
      >
        <Months
          value={monthOf(value)}
          counts={counts}
          gridRef={grid}
          onPick={(month) => {
            setOpen(false)
            onPick(month)
          }}
        />
      </PopoverPopup>
    </Popover>
  )
}

/** What the popup holds, drawn anew each time it opens: on the month chosen. */
function Months({
  value,
  counts,
  gridRef,
  onPick,
}: {
  value: Month
  counts: Props['counts']
  gridRef: React.RefObject<HTMLDivElement | null>
  onPick: (month: string) => void
}) {
  const { t } = useTranslation()
  // The month the keyboard is on; the year shown is its year.
  const [at, setAt] = useState<Month>(value)
  // The first year of the row, which stands still while a year in it is
  // pressed: a row that moved under the pointer would hide what was pressed.
  const [first, setFirst] = useState(value.year - Math.floor(YEARS / 2))
  const now = monthKey(monthOf(today()))
  const chosen = monthKey(value)

  const go = (next: Month) => {
    setAt(next)
    if (next.year < first) setFirst(next.year)
    else if (next.year >= first + YEARS) setFirst(next.year - YEARS + 1)
  }
  const turn = (by: number) => {
    setFirst(first + by)
    setAt({ ...at, year: at.year + by })
  }

  const onKeyDown = (event: KeyboardEvent) => {
    const by = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -COLUMNS,
      ArrowDown: COLUMNS,
      PageUp: -12,
      PageDown: 12,
    }[event.key]
    if (by === undefined || event.altKey || event.ctrlKey || event.metaKey) return
    event.preventDefault()
    const next = shiftMonth(at, by)
    go(next)
    // The button is the same one by its place in the year, so it is there to
    // be focused before the year is redrawn.
    gridRef.current?.querySelector<HTMLElement>(`[data-month="${next.month}"]`)?.focus()
  }

  return (
    <div className="flex flex-col gap-2">
      <div
        role="group"
        aria-label={t('monthPicker.year')}
        className="flex items-center justify-between gap-0.5"
      >
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('monthPicker.earlier')}
          title={t('monthPicker.earlier')}
          onClick={() => turn(-YEARS)}
        >
          <ChevronLeft aria-hidden />
        </Button>
        {Array.from({ length: YEARS }, (_, index) => first + index).map((year) => (
          <Button
            key={year}
            size="sm"
            variant={year === at.year ? 'soft' : 'icon'}
            aria-pressed={year === at.year}
            onClick={() => setAt({ ...at, year })}
            className="px-1.5 tabular-nums"
          >
            {year}
          </Button>
        ))}
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={t('monthPicker.later')}
          title={t('monthPicker.later')}
          onClick={() => turn(YEARS)}
        >
          <ChevronRight aria-hidden />
        </Button>
      </div>
      <div
        ref={gridRef}
        role="group"
        aria-label={t('monthPicker.month')}
        onKeyDown={onKeyDown}
        className="grid grid-cols-4 gap-1"
      >
        {Array.from({ length: 12 }, (_, index) => index + 1).map((month) => {
          const key = monthKey({ year: at.year, month })
          const count = counts?.get(key) ?? 0
          const name = formatMonth(at.year, month)
          return (
            <Button
              key={month}
              data-month={month}
              variant={key === chosen ? 'primary' : 'icon'}
              aria-pressed={key === chosen}
              aria-current={key === now ? 'date' : undefined}
              aria-label={count > 0 ? t('monthPicker.holds', { month: name, count }) : name}
              tabIndex={month === at.month ? 0 : -1}
              onClick={() => onPick(key)}
              className={cn(
                'h-auto min-w-0 flex-col gap-0 px-1 py-1.5 first-letter:uppercase',
                key === now && key !== chosen && 'text-accent-2',
              )}
            >
              <span className="first-letter:uppercase">{formatMonthName(month)}</span>
              {counts !== undefined && (
                <span
                  className={cn(
                    'text-2xs font-normal tabular-nums',
                    key !== chosen && 'text-faint',
                    count === 0 && 'opacity-0',
                  )}
                >
                  {count}
                </span>
              )}
            </Button>
          )
        })}
      </div>
    </div>
  )
}
