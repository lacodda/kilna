import { useEffect, useEffectEvent, type RefObject } from 'react'
import type { Difference, LineSpan } from '@/lib/diff'
import { useEntryState } from '@/lib/trail'

/** The height of what stands over each column, and stays there (`ColumnHead`). */
const HEAD = 36

interface Options {
  places: readonly Difference[]
  /** Which two texts these are, or null while they are not side by side. */
  pair: string | null
  /** The box both columns scroll in, and the column of the open text. */
  scroller: RefObject<HTMLElement | null>
  column: RefObject<HTMLElement | null>
}

/** The walk over the differences of two texts. */
export interface DifferenceWalk {
  /** The one looked at, counted from 0. */
  at: number
  of: number
  place: Difference | undefined
  /** To the next one, or the one before it; round at the ends. */
  step: (by: 1 | -1) => Difference | undefined
}

/**
 * Where the two texts of a comparison part, one place at a time (v1.39).
 *
 * A comparison opens on the first of them: the two were put side by side to
 * see what changed, and a text whose first lines are the same showed none of
 * it. The place is kept with the screen, for these two texts; a word typed
 * into one of them moves no line on its own.
 */
export function useDifferences({ places, pair, scroller, column }: Options): DifferenceWalk {
  const [stood, setStood] = useEntryState<{ pair: string; at: number } | null>(
    'versions.difference',
    null,
  )
  const kept = stood !== null && stood.pair === pair ? stood.at : 0
  const at = Math.max(0, Math.min(kept, places.length - 1))

  const show = (place: Difference | undefined) => {
    if (place === undefined || scroller.current === null) return
    const older = scroller.current.querySelector('aside')
    bringIntoView(scroller.current, [
      ...linesAt(column.current, place.after),
      ...linesAt(older, place.before),
    ])
  }
  const open = useEffectEvent(() => show(places[at]))
  useEffect(() => {
    if (pair !== null) open()
  }, [pair])

  const step = (by: 1 | -1) => {
    if (pair === null || places.length === 0) return undefined
    const next = (at + by + places.length) % places.length
    setStood({ pair, at: next })
    show(places[next])
    return places[next]
  }
  return { at, of: places.length, place: pair === null ? undefined : places[at], step }
}

/** The lines of a span as they are drawn. None where the text is drawn by the
 *  renderer: the lines of the other side say where it is. */
function linesAt(within: HTMLElement | null, span: LineSpan): Element[] {
  if (within === null || span.count === 0) return []
  return [span.from, span.from + span.count - 1].flatMap((line) => {
    const drawn = within.querySelector(`[data-line="${String(line)}"]`)
    return drawn === null ? [] : [drawn]
  })
}

/**
 * Both sides of a difference in the window, the text moved no more than that
 * takes: not at all while they are in view, and to the middle when they are
 * not. Where they stand too far apart to be seen at once, the open text's side
 * is the one shown.
 */
function bringIntoView(box: HTMLElement, lines: readonly Element[]): void {
  if (lines.length === 0) return
  const view = box.getBoundingClientRect()
  const room = view.height - HEAD
  const rects = lines.map((line) => line.getBoundingClientRect())
  const top = Math.min(...rects.map((rect) => rect.top))
  const bottom = Math.max(...rects.map((rect) => rect.bottom))
  if (top >= view.top + HEAD && bottom <= view.bottom) return
  const above = bottom - top <= room ? (room - (bottom - top)) / 2 : room / 3
  const first = bottom - top <= room ? top : rects[0]!.top
  box.scrollTop += first - view.top - HEAD - above
}
