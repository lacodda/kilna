import {
  useContext,
  type CSSProperties,
  type HTMLAttributes,
  type ReactNode,
  type Ref,
} from 'react'
import { accentFor, coverStyle } from '@/lib/cover'
import { cn } from '@/lib/utils'
import { BigCalendarDayContext } from '@/components/ui/big-calendar-item'
import { Scroll } from '@/components/Scroll'

interface Props extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  ref?: Ref<HTMLButtonElement>
  /** The work it is of, for its colour. */
  workId: string
  /** Its cover, where it has one. */
  cover?: string
  /** The line over the name: the hour and the marks. */
  face?: ReactNode
  /** The whole of it in words, on hover. */
  hint: string
  /** A plan rather than a booking: dashed. */
  tentative?: boolean
  /** It went out: quieter, as the month's line is. */
  done?: boolean
  children: ReactNode
}

/**
 * One thing on a day of the week (v0.237): its picture, its hour and marks,
 * its name whole.
 *
 * The week drew the month's line of twenty-four pixels in a column five
 * hundred tall: ten letters of a name, no hour and no cover, over a screen of
 * nothing. A month is read for which weeks are empty, and a line each is right
 * there; a week is read for what goes out in it.
 *
 * The colours are the line's - `BigCalendarItem` - so that a release is the
 * same colour in the month and in the week.
 */
export function DayCard({
  ref,
  workId,
  cover,
  face,
  hint,
  tentative = false,
  done = false,
  children,
  className,
  onClick,
  ...props
}: Props) {
  const inCursorDay = useContext(BigCalendarDayContext)
  return (
    // eslint-disable-next-line dowel/no-raw-button -- a card of a day, several lines tall: Button and RowButton are one line, and BigCalendarItem is one by its rule
    <button
      ref={ref}
      type="button"
      title={hint}
      tabIndex={inCursorDay === false ? -1 : 0}
      onClick={onClick}
      className={cn(
        'flex w-full min-w-0 shrink-0 flex-col gap-1 overflow-hidden rounded-md p-1 text-start text-xs',
        'ring-in hover:inset-ring hover:inset-ring-line-2',
        'focus-visible:outline-2 focus-visible:-outline-offset-1 focus-visible:outline-accent',
        onClick !== undefined && 'cursor-pointer',
        tentative
          ? 'border border-dashed font-medium text-dim'
          : cn('forced-edge', done ? 'font-medium' : 'font-semibold'),
        className,
      )}
      style={tint(accentFor(workId), tentative, done)}
      {...props}
    >
      {cover !== undefined && (
        <span
          aria-hidden
          className="aspect-video w-full shrink-0 rounded-sm"
          style={coverStyle(workId, cover)}
        />
      )}
      {face !== undefined && (
        <span className="flex w-full min-w-0 flex-wrap items-center gap-x-1 gap-y-0.5 [&_svg:not([class*=size-])]:size-3">
          {face}
        </span>
      )}
      <span className="line-clamp-4 w-full break-words">{children}</span>
    </button>
  )
}

/** What a day of the week holds, as tall as it is: scrolled inside its column
 *  when it holds more than the column does. */
export function WeekDay({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Scroll label={label} className="min-h-0 flex-1" contentClassName="flex flex-col gap-1">
      {children}
    </Scroll>
  )
}

/** The month line's own mixes (`BigCalendarItem`). */
const QUIET_INK = 'color-mix(in oklab, var(--dim), var(--text))'

function tint(color: string, tentative: boolean, done: boolean): CSSProperties {
  if (tentative) return { borderColor: color }
  return {
    background: `color-mix(in oklab, ${color} ${done ? 15 : 30}%, transparent)`,
    color: `color-mix(in oklab, ${color} 30%, ${done ? QUIET_INK : 'var(--text)'})`,
  }
}
