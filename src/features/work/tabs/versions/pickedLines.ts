import { useEffect, useState, type RefObject } from 'react'
import { selectedSpan } from '@/lib/drawnText'
import { READING_TEXT } from '@/features/work/tabs/versions/ReadingText'
import { linesOf } from '@/features/work/tabs/versions/lineBoxes'

/** What is selected of a version's text. */
export interface PickedLines {
  /** The lines it touches, both ends in it, from 0. */
  from: number
  to: number
  /** The characters themselves. */
  text: string
  /** Whether it was picked in the box the text is typed into. */
  writing: boolean
}

/** What is selected of a text being read. */
function readSpan(column: HTMLElement, text: string): { start: number; end: number } | null {
  const selection = document.getSelection()
  if (selection === null || selection.rangeCount === 0 || selection.isCollapsed) return null
  const anchor = selection.anchorNode
  const root = (anchor instanceof Element ? anchor : anchor?.parentElement)?.closest(
    `[${READING_TEXT}]`,
  )
  return root == null || !column.contains(root)
    ? null
    : selectedSpan(root, text, selection.getRangeAt(0))
}

function pickedIn(column: HTMLElement, text: string): PickedLines | null {
  const active = document.activeElement
  const field = active instanceof HTMLTextAreaElement && column.contains(active) ? active : null
  const span =
    field === null
      ? readSpan(column, text)
      : { start: field.selectionStart, end: field.selectionEnd }
  if (span === null) return null
  const picked = text.slice(span.start, span.end)
  if (picked.trim() === '') return null
  return { ...linesOf(text, span.start, span.end), text: picked.trim(), writing: field !== null }
}

/**
 * What is selected in the text drawn in `column`, once the selection is made:
 * nothing is said while the pointer is still dragging it.
 */
export function usePickedLines(
  column: RefObject<HTMLElement | null>,
  text: string,
): PickedLines | null {
  const [picked, setPicked] = useState<PickedLines | null>(null)
  useEffect(() => {
    let pressed = false
    const read = () => {
      const box = column.current
      setPicked((before) => {
        const next = pressed || box === null ? null : pickedIn(box, text)
        return JSON.stringify(before) === JSON.stringify(next) ? before : next
      })
    }
    // A press inside the bar over the selection is not a new selection: the
    // bar keeps the focus where it was, and the press ends as it began.
    const down = (event: PointerEvent) => {
      if (event.target instanceof Element && event.target.closest('[data-lines-bar]')) return
      pressed = true
    }
    const up = () => {
      if (!pressed) return
      pressed = false
      // The selection a click takes away is gone only after the release.
      setTimeout(read, 0)
    }
    read()
    document.addEventListener('selectionchange', read)
    document.addEventListener('pointerdown', down)
    document.addEventListener('pointerup', up)
    document.addEventListener('pointercancel', up)
    return () => {
      document.removeEventListener('selectionchange', read)
      document.removeEventListener('pointerdown', down)
      document.removeEventListener('pointerup', up)
      document.removeEventListener('pointercancel', up)
    }
  }, [column, text])
  return picked
}
