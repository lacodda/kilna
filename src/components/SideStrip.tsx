import { useRef, type ReactNode, type RefObject } from 'react'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useEdges } from '@/lib/overflow'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'

interface Props {
  /** What the strip is, for whoever cannot see it. */
  label: string
  /** The words of the two chevrons. */
  backLabel: string
  moreLabel: string
  /** The scrolling box itself, for a screen that brings something into view. */
  stripRef?: RefObject<HTMLElement | null>
  /** On the strip's own place in the row around it. */
  className?: string
  /** On the row inside: its gaps and its padding. */
  rowClassName?: string
  /** On each chevron, where the row's middle is not the strip's. */
  edgeClassName?: string
  /** The token of what the strip lies on, which its ends fade into. */
  ground?: 'raise' | 'bg'
  children: ReactNode
}

/**
 * A row of links that scrolls sideways in the room it is given: the card's
 * tabs, and the covers beside them (v0.246).
 *
 * It scrolls without a scrollbar, which a strip this shallow cannot spare the
 * height for, and says so at the end that goes on: a fade over the last thing
 * in view and a chevron that scrolls by most of a strip. Until v0.80 the tabs
 * past the edge simply were not there for anyone who did not know to scroll.
 */
export function SideStrip({
  label,
  backLabel,
  moreLabel,
  stripRef,
  className,
  rowClassName,
  edgeClassName,
  ground = 'raise',
  children,
}: Props) {
  const own = useRef<HTMLElement>(null)
  const strip = stripRef ?? own
  const row = useRef<HTMLDivElement>(null)
  const edges = useEdges(strip, row)

  const page = (direction: 1 | -1) => {
    const element = strip.current
    if (element === null) return
    element.scrollTo({
      left: element.scrollLeft + direction * element.clientWidth * 0.8,
      behavior: 'smooth',
    })
  }

  return (
    <div className={cn('relative flex min-w-0', className)}>
      {/* The vertical axis is clipped explicitly: `overflow-x-auto` alone
          leaves it at `auto`, and a strip one pixel taller than its box was
          enough for WebView2 to reserve a vertical scrollbar down the side of
          the tabs. */}
      <nav
        ref={strip}
        aria-label={label}
        className="min-w-0 flex-1 overflow-x-auto overflow-y-hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        // A mouse wheel turns a strip that only scrolls sideways: nothing
        // around it scrolls down, so there is no other scroll to take from.
        onWheel={(event) => {
          if (Math.abs(event.deltaY) > Math.abs(event.deltaX)) {
            event.currentTarget.scrollLeft += event.deltaY
          }
        }}
      >
        {/* `w-max`: the row is as wide as what it holds, so the strip measures
            that rather than what it shows. */}
        <div ref={row} className={cn('flex w-max min-w-full', rowClassName)}>
          {children}
        </div>
      </nav>

      {edges.start && (
        <Edge
          side="start"
          label={backLabel}
          ground={ground}
          className={edgeClassName}
          onPage={() => page(-1)}
        />
      )}
      {edges.end && (
        <Edge
          side="end"
          label={moreLabel}
          ground={ground}
          className={edgeClassName}
          onPage={() => page(1)}
        />
      )}
    </div>
  )
}

/** How far the fade at an end reaches into the strip, in pixels: `w-12`. */
export const FADE = 48

/**
 * The sign that the strip goes on past one of its ends: a fade over what is
 * cut by the edge, and a chevron that scrolls toward the rest.
 *
 * The chevron is for the pointer. The keyboard walks the links themselves,
 * and the strip scrolls each into view as it takes focus - so the chevron is
 * kept out of the tab order and the reading, the way the design system keeps
 * a tab's close cross.
 */
function Edge({
  side,
  label,
  ground,
  className,
  onPage,
}: {
  side: 'start' | 'end'
  label: string
  ground: string
  className?: string
  onPage: () => void
}) {
  const Chevron = side === 'start' ? ChevronLeft : ChevronRight
  return (
    <div
      className={cn(
        'pointer-events-none absolute inset-y-0 flex w-12 items-center',
        side === 'start' ? 'left-0 justify-start' : 'right-0 justify-end',
      )}
      // The ground around it, solid under the chevron and thinning over
      // what it cuts. Written out rather than as gradient utilities, whose
      // `bg-linear-*` the token check reads as a colour the theme lacks.
      style={{
        background: `linear-gradient(to ${side === 'start' ? 'right' : 'left'}, var(--${ground}) 45%, transparent)`,
      }}
    >
      <Button
        variant="icon"
        size="icon-xs"
        tabIndex={-1}
        aria-hidden
        title={label}
        onClick={onPage}
        className={cn('pointer-events-auto', className)}
      >
        <Chevron aria-hidden />
      </Button>
    </div>
  )
}
