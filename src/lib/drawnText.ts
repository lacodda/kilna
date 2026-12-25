import { useEffect, type RefObject } from 'react'

/*
 * A copy out of a text drawn line by line is the text's own characters.
 *
 * A version read on the page is drawn by `MarkedText` as a block per line
 * (`[data-line]`), and the page is not the text: a blank line is drawn as a
 * space so it has a height, the last line ends in one so it exists, and a
 * drag that strays over the edge of the text takes the head of the column
 * beside it, or a line break for it. So what a copy puts on the clipboard is
 * read off the text rather than off the page: the characters between the two
 * ends of the selection, the ends held to the text it began in (v0.265).
 */

/** The text each drawn text was drawn from, for the copy that reads it. */
const drawn = new WeakMap<Element, string>()

/** Marks the box a drawn text stands in, so a selection begun in it is found. */
const DRAWN = 'data-drawn-text'

/**
 * Which characters `range` takes of `text`, drawn inside `root` as one
 * `[data-line]` block per line. An end that falls before the text is its start,
 * one that falls after is its end.
 */
export function selectedSpan(
  root: Element,
  text: string,
  range: Range,
): { start: number; end: number } {
  const lines = text.split('\n')
  const starts: number[] = []
  let offset = 0
  for (const line of lines) {
    starts.push(offset)
    offset += line.length + 1
  }
  const rows = [...root.querySelectorAll('[data-line]')]

  const at = (node: Node, inNode: number): number => {
    const row = (node instanceof Element ? node : node.parentElement)?.closest('[data-line]')
    if (row != null && root.contains(row)) {
      const index = Number(row.getAttribute('data-line'))
      if (!Number.isInteger(index) || index >= lines.length) return text.length
      const before = document.createRange()
      before.selectNodeContents(row)
      before.setEnd(node, inNode)
      // Held to the line: what is drawn past its last letter is not text.
      return starts[index]! + Math.min(before.toString().length, lines[index]!.length)
    }
    // Between lines, or outside them: the start of the first line after it.
    const point = document.createRange()
    point.setStart(node, inNode)
    point.collapse(true)
    for (const [index, one] of rows.entries()) {
      const line = document.createRange()
      line.selectNodeContents(one)
      if (point.compareBoundaryPoints(Range.START_TO_START, line) <= 0) {
        return index < lines.length ? starts[index]! : text.length
      }
    }
    return text.length
  }

  const start = at(range.startContainer, range.startOffset)
  const end = at(range.endContainer, range.endOffset)
  return { start, end: Math.max(start, end) }
}

/** Those characters themselves. */
export function selectedSlice(root: Element, text: string, range: Range): string {
  const { start, end } = selectedSpan(root, text, range)
  return text.slice(start, end)
}

/**
 * One listener for the window rather than one per text: the event goes to
 * wherever the selection starts on the page, which after a drag upwards is
 * not the text it began in. The text is the one the selection was begun in.
 */
function copyDrawn(event: ClipboardEvent) {
  // A field has a selection of its own, and copies it itself.
  if (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement)
    return
  const selection = document.getSelection()
  if (selection === null || selection.rangeCount === 0 || selection.isCollapsed) return
  const anchor = selection.anchorNode
  const root = (anchor instanceof Element ? anchor : anchor?.parentElement)?.closest(`[${DRAWN}]`)
  const text = root == null ? undefined : drawn.get(root)
  if (root == null || text === undefined || event.clipboardData === null) return
  event.clipboardData.setData('text/plain', selectedSlice(root, text, selection.getRangeAt(0)))
  event.preventDefault()
}

let listening = 0

/**
 * Says that the box `ref` names holds `text` drawn line by line, and nothing
 * else drawn that way: a copy of a selection begun in it is cut from `text`.
 * With no text - a body the renderer draws as prose - the box is left alone.
 */
export function useDrawnText(ref: RefObject<Element | null>, text: string | null): void {
  useEffect(() => {
    const box = ref.current
    if (box === null || text === null) return
    drawn.set(box, text)
    box.setAttribute(DRAWN, '')
    return () => {
      drawn.delete(box)
      box.removeAttribute(DRAWN)
    }
  }, [ref, text])
  useEffect(() => {
    if (listening++ === 0) document.addEventListener('copy', copyDrawn)
    return () => {
      if (--listening === 0) document.removeEventListener('copy', copyDrawn)
    }
  }, [])
}
