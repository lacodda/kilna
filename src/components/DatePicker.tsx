import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Calendar as CalendarIcon } from 'lucide-react'
import { Popover, PopoverPopup, PopoverTrigger } from '@/components/ui/popover'
import { Calendar } from '@/components/ui/calendar'
import { formatDay } from '@/lib/format'
import { cn } from '@/lib/utils'

export interface DayFieldProps {
  /// ISO date (yyyy-mm-dd) or an empty string for "not picked yet".
  value: string
  onChange: (value: string) => void
  placeholder?: string
  className?: string
  /** Put on the trigger, so a `Field` caption can name it by `htmlFor`. */
  id?: string
  'aria-label'?: string
  'aria-describedby'?: string
}

/*
 * A popover calendar instead of a native `<input type="date">`: the platform
 * control cannot be styled to match the rest of the app and reads as foreign.
 *
 * The month and the panel are dowel's, and this file is the app's own shape
 * around them - the empty string for "no date", and the date shown as the ISO
 * string it is stored as. The line's own DatePicker writes the date out long
 * ("30 September 2026"), which is kinder to read in isolation and wrong here:
 * a slot is compared against the grid, the queue and the release row, all of
 * which are `yyyy-mm-dd` in tabular figures, and one long-form date among them
 * is the one thing on the screen that has to be translated back before it can
 * be compared.
 *
 * Until v0.69 the popover was Radix - the only Radix left in the window, every
 * other overlay being Base UI on dowel's tokens. It put `z-index: 50` inline
 * on a wrapper this app never rendered, which is why the month drew under the
 * dialog that opened it no matter what class the content carried. dowel's
 * `layer.tsx` is the other half of that fix: the popover asks for the raised
 * host of whatever overlay it is opened in, so nothing here has to.
 */
export function DatePicker({ onChange, ...field }: DayFieldProps) {
  const { t } = useTranslation()
  return (
    <DayField {...field}>
      {(close) => (
        <PopoverPopup arrow={false} className="w-auto p-3">
          <Calendar
            // Empty means no date, and the month has no opinion about an
            // empty string.
            value={field.value === '' ? undefined : field.value}
            aria-label={field['aria-label'] ?? field.placeholder}
            previousMonthLabel={t('calendar.previousMonth')}
            nextMonthLabel={t('calendar.nextMonth')}
            onValueChange={(next) => {
              onChange(next)
              // Picking a day is the whole errand: the panel closes rather
              // than waiting for a second, dismissing click.
              close()
            }}
          />
        </PopoverPopup>
      )}
    </DayField>
  )
}

/**
 * The box a day is shown in, and what opens under it: the month above, or the
 * month that shows what its days hold (`SlotPicker`).
 */
export function DayField({
  value,
  placeholder,
  className,
  id,
  'aria-label': ariaLabel,
  'aria-describedby': ariaDescribedBy,
  children,
}: Omit<DayFieldProps, 'onChange'> & {
  /** The popup, given the way to close it. */
  children: (close: () => void) => ReactNode
}) {
  const [open, setOpen] = useState(false)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        id={id}
        aria-label={ariaLabel}
        aria-describedby={ariaDescribedBy}
        className={cn(
          'flex h-control w-full cursor-pointer items-center gap-2 rounded-md border border-line px-2.5 text-sm transition-colors hover:border-line-2',
          'focus-visible:outline-2 focus-visible:outline-offset-0 focus-visible:outline-accent',
          className,
        )}
      >
        <CalendarIcon aria-hidden className="size-4 shrink-0 text-faint" />
        {value === '' ? (
          <span className="text-faint">{placeholder}</span>
        ) : (
          // Said as every list says a day (v0.197): a comment's row read
          // "10 Nov" and its own field "2026-11-10", one date in two ways.
          <time dateTime={value} className="tabular-nums">
            {formatDay(value)}
          </time>
        )}
      </PopoverTrigger>
      {children(() => setOpen(false))}
    </Popover>
  )
}
