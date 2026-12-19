import { useRef } from 'react'

/** A list's ticked rows: which, and the ways of ticking them. */
export interface Ticks {
  /** The ticked rows on show, in the order they stand. */
  chosen: string[]
  /** Every row on show is ticked. */
  all: boolean
  toggle: (id: string, extend: boolean) => void
  toggleAll: () => void
  clear: () => void
}

/**
 * The ticked rows of a list, for the acts that take several at once.
 *
 * `shown` is what the filters leave, in the order on the screen. A row ticked
 * and then filtered out is not among the chosen: an act must not reach what
 * cannot be seen.
 */
export function useTicks(
  shown: readonly string[],
  ticked: ReadonlySet<string>,
  onChange: (next: ReadonlySet<string>) => void,
): Ticks {
  // The row ticked last: where a run taken with Shift begins.
  const anchor = useRef<string | null>(null)
  const chosen = shown.filter((id) => ticked.has(id))
  const all = chosen.length > 0 && chosen.length === shown.length

  const toggle = (id: string, extend: boolean) => {
    const next = new Set(ticked)

    // Shift-click takes everything between, in the order the list is showing -
    // which is the order a person sees and means.
    const from = anchor.current
    if (extend && from !== null && from !== id) {
      const start = shown.indexOf(from)
      const end = shown.indexOf(id)
      if (start !== -1 && end !== -1) {
        const [lo, hi] = start < end ? [start, end] : [end, start]
        // The anchor's own state decides the run: dragging out of a selection
        // clears the span, dragging out of an empty one fills it.
        const adding = ticked.has(from)
        for (const one of shown.slice(lo, hi + 1)) {
          if (adding) next.add(one)
          else next.delete(one)
        }
        onChange(next)
        return
      }
    }

    if (!next.delete(id)) next.add(id)
    anchor.current = id
    onChange(next)
  }

  return {
    chosen,
    all,
    toggle,
    toggleAll: () => onChange(new Set(all ? [] : shown)),
    clear: () => onChange(new Set()),
  }
}
