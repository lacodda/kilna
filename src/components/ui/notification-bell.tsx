import { Children, useId, useState, type ReactNode } from 'react'
import { cn, type HeadingLevel } from 'dowel-ui'
import { Button } from './button'
import { Popover, PopoverPopup, PopoverTitle, PopoverTrigger } from './popover'
import { ScrollArea } from './scroll-area'

/*
 * The bell in the title bar, lit by what asks to be looked at.
 *
 * A bell that is always lit is a bell nobody reads, so the count is the
 * product's decision and this draws it: nothing at zero, the number past
 * that, `9+` past nine. Pressing it does not leave the screen - the last few
 * entries open under it and the whole history is one more click, which is
 * the shape every product converged on once the first one tried a page.
 *
 * What is in the list is the product's: the rows are `children`, because a
 * journal entry, a failed upload and a comment are three different lines and
 * one component cannot draw them. What is shared is the frame around them -
 * the trigger with its badge, the heading with the button that clears the
 * count, the empty line, and the footer that leads to everything.
 *
 * Built on Popover and Button rather than on a `<div>` of its own, so the
 * panel opens, positions and closes the way every other panel does.
 *
 * The bell is named by its label and then by the count it shows -
 * "Notifications 3". The label alone was a name without the number drawn on
 * the button, and someone telling voice control what they see says it
 * (WCAG 2.5.3). The tooltip is the same words, so it is not read twice.
 */

export interface NotificationBellProps {
  /** How many things ask to be looked at. Nothing is drawn at zero. */
  count: number
  /** What the bell is called, for a screen reader and the tooltip. */
  label: string
  /** The heading of the panel. */
  title: string
  /** Where the panel's heading stands in the outline: `3` by default. */
  level?: HeadingLevel
  /** Open, controlled. Left out, the bell manages itself. */
  open?: boolean
  /** Told when the panel opens or closes, whether the bell is controlled or
   * manages itself. */
  onOpenChange?: (open: boolean) => void
  /** The button that clears the count, shown only while there is one. */
  markAllLabel?: string
  /** Called when the mark-all button is pressed. The button is drawn only
   * with `markAllLabel` and while `count` is above zero. */
  onMarkAll?: () => void
  /** The footer button, which closes the panel and hands over. */
  seeAllLabel?: string
  /** Called after the panel closes, when the footer button is pressed. The
   * footer is drawn only with `seeAllLabel`. */
  onSeeAll?: () => void
  /** What the list says when there are no rows. */
  emptyLabel: string
  /** The rows. */
  children?: ReactNode
  /** While the product is clearing the count: the button waits. */
  busy?: boolean
  className?: string
}

export function NotificationBell({
  count,
  label,
  title,
  level = 3,
  open,
  onOpenChange,
  markAllLabel,
  onMarkAll,
  seeAllLabel,
  onSeeAll,
  emptyLabel,
  children,
  busy = false,
  className,
}: NotificationBellProps) {
  const [own, setOwn] = useState(false)
  const isOpen = open ?? own
  const setOpen = (next: boolean) => {
    setOwn(next)
    onOpenChange?.(next)
  }
  const empty = Children.count(children) === 0
  const badge = count > 9 ? '9+' : count > 0 ? String(count) : undefined
  const labelId = useId()
  const badgeId = useId()
  const Heading = `h${level}` as const

  return (
    <Popover open={isOpen} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="icon"
            size="icon-sm"
            className={cn('relative', className)}
            title={badge === undefined ? label : `${label} ${badge}`}
            aria-labelledby={badge === undefined ? labelId : `${labelId} ${badgeId}`}
          />
        }
      >
        <span id={labelId} hidden>
          {label}
        </span>
        <Bell />
        {badge !== undefined ? (
          <span
            id={badgeId}
            data-badge
            className={cn(
              'absolute -right-0.5 -top-0.5 min-w-3.5 rounded-full bg-warn px-1',
              'text-center font-mono text-2xs leading-3.5 text-on-warn',
            )}
          >
            {badge}
          </span>
        ) : null}
      </PopoverTrigger>
      <PopoverPopup align="end" arrow={false} size="lg" className="p-0">
        <header className="flex items-center gap-2 border-b border-line px-3 py-2">
          {/* The popover's title, drawn at the level asked for: Base UI names
            * the popup by it. A bare heading left the dialog with no name. */}
          <PopoverTitle render={<Heading />}>{title}</PopoverTitle>
          {count > 0 && markAllLabel ? (
            <Button variant="ghost" size="sm" className="ml-auto" disabled={busy} onClick={onMarkAll}>
              {markAllLabel}
            </Button>
          ) : null}
        </header>
        {/* The list scrolls under the line's overlay bar, so a twelfth
          * notice does not take the width of a bar from the eleven above it.
          * Drawn as a plain box: the popover is named by its title, and a
          * name on the list as well would say it twice. */}
        <ScrollArea
          render={<div />}
          orientation="vertical"
          className="max-h-80"
          viewportClassName="overscroll-contain"
          contentClassName="px-3"
        >
          {empty ? <p className="py-3 text-sm text-dim">{emptyLabel}</p> : children}
        </ScrollArea>
        {seeAllLabel ? (
          <footer className="border-t border-line p-2">
            <Button
              variant="ghost"
              size="sm"
              className="w-full"
              onClick={() => {
                setOpen(false)
                onSeeAll?.()
              }}
            >
              {seeAllLabel}
            </Button>
          </footer>
        ) : null}
      </PopoverPopup>
    </Popover>
  )
}

function Bell() {
  return (
    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden>
      <path d="M4 11V7.5a4 4 0 0 1 8 0V11l1 1.5H3z" strokeLinejoin="round" />
      <path d="M6.5 13.5a1.5 1.5 0 0 0 3 0" strokeLinecap="round" />
    </svg>
  )
}
