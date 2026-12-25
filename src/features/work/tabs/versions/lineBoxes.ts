import { useLayoutEffect, useState, type RefObject } from 'react'

/** Where a line stands in the column of its text, in pixels from its top. */
export interface LineBox {
  top: number
  height: number
}

/**
 * Where each line of a text drawn line by line (`[data-line]`) stands in
 * `column`: read off the page, since a line wraps as the width asks. The same
 * for a text being read and for the mirror under one being typed. Nothing is
 * measured while nobody needs it.
 */
export function useLineBoxes(
  column: RefObject<HTMLElement | null>,
  text: string,
  wanted: boolean,
): readonly LineBox[] {
  const [boxes, setBoxes] = useState<readonly LineBox[]>([])
  useLayoutEffect(() => {
    const box = column.current
    if (box === null || !wanted) return
    const measure = () => {
      const from = box.getBoundingClientRect().top
      const next = [...box.querySelectorAll('[data-line]')].map((line) => {
        const rect = line.getBoundingClientRect()
        return { top: rect.top - from, height: rect.height }
      })
      setBoxes((before) => (same(before, next) ? before : next))
    }
    measure()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    return () => observer.disconnect()
  }, [column, text, wanted])
  return boxes
}

const same = (a: readonly LineBox[], b: readonly LineBox[]): boolean =>
  a.length === b.length &&
  a.every((box, index) => box.top === b[index]!.top && box.height === b[index]!.height)

/** The lines a run of characters touches, both ends in it, from 0. A run that
 *  ends where a line begins has taken nothing of that line. */
export function linesOf(text: string, start: number, end: number): { from: number; to: number } {
  const at = (index: number) => text.slice(0, index).split('\n').length - 1
  const from = at(start)
  return { from, to: Math.max(from, at(Math.max(start, end - 1))) }
}
