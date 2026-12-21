import { useEffect, useEffectEvent, useState, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import { between, touches, type Box } from './choosing'

/** How far a press moves before it draws a band: less is a click. */
const SLACK = 5
/** How near the region's edge the pointer scrolls it: at the edge or past
 *  it, as a file manager's does - a band drawn to the top row near the
 *  edge does not set the region moving. */
const EDGE = 12
/** The most it scrolls in a frame. */
const FASTEST = 24

/** Where a band may not begin: on anything a press does something to, and
 *  on a tile, whose press carries the file. */
const NOT_HERE =
  'button, a, input, textarea, select, label, [role="checkbox"], [role="menuitem"], [contenteditable="true"], [data-file-tile]'

interface Drag {
  pointer: number
  /** Where it began, in the region's content: scrolling moves it with the
   *  files under it. */
  start: { x: number; y: number }
  /** Where the pointer is, on the screen. */
  at: { x: number; y: number }
  /** What stays chosen whatever the band takes: what was, with Ctrl or
   *  Shift held, else nothing. */
  keep: ReadonlySet<string>
  drawing: boolean
  /** The keys the band took last, said as one text: a move that takes the
   *  same files changes nothing. */
  took: string
  first: string | null
}

/**
 * A band drawn over a work's files from the empty part of their region
 * (v0.263, wish 10057): every file it touches is chosen, as a file
 * manager's does - with Ctrl or Shift held, besides those chosen already.
 * The region scrolls while the pointer stands at its edge, and the band
 * grows with it. It draws over everything and catches no press.
 */
export function useChoiceBand(
  region: RefObject<HTMLElement | null>,
  {
    enabled,
    chosen,
    onChoose,
  }: {
    enabled: boolean
    /** The files chosen when a band begins. */
    chosen: () => ReadonlySet<string>
    /** What the band chooses now, and the first file of it in the order
     *  the files stand - where a Shift press runs from next. */
    onChoose: (keys: ReadonlySet<string>, first: string | null) => void
  },
): ReactNode {
  const [drawn, setDrawn] = useState<Box | null>(null)
  const was = useEffectEvent(chosen)
  const choose = useEffectEvent(onChoose)

  useEffect(() => {
    const box = region.current
    if (box === null || !enabled) return
    let drag: Drag | null = null
    let frame = 0

    const inContent = (x: number, y: number) => {
      const edges = box.getBoundingClientRect()
      return { x: x - edges.left + box.scrollLeft, y: y - edges.top + box.scrollTop }
    }

    // The band on the screen, and every file it touches chosen.
    const place = () => {
      if (drag === null) return
      const edges = box.getBoundingClientRect()
      const band = between(drag.start, inContent(drag.at.x, drag.at.y))
      const dx = edges.left - box.scrollLeft
      const dy = edges.top - box.scrollTop
      const onScreen = {
        left: band.left + dx,
        right: band.right + dx,
        top: band.top + dy,
        bottom: band.bottom + dy,
      }
      // Drawn inside the region: the part scrolled out of it is not seen.
      setDrawn({
        left: Math.max(onScreen.left, edges.left),
        top: Math.max(onScreen.top, edges.top),
        right: Math.min(onScreen.right, edges.right),
        bottom: Math.min(onScreen.bottom, edges.bottom),
      })
      const keys = new Set(drag.keep)
      let first: string | null = null
      for (const item of box.querySelectorAll<HTMLElement>('[data-file-key]')) {
        const key = item.dataset.fileKey
        if (key === undefined || !touches(onScreen, item.getBoundingClientRect())) continue
        keys.add(key)
        first ??= key
      }
      const took = [...keys].join('\n')
      if (took === drag.took) return
      drag.took = took
      drag.first = first
      choose(keys, first)
    }

    // While the pointer stands at the region's edge, the region scrolls.
    const tick = () => {
      if (drag === null) return
      const edges = box.getBoundingClientRect()
      const y = drag.at.y
      const by =
        y < edges.top + EDGE
          ? -Math.min(FASTEST, Math.ceil((edges.top + EDGE - y) / 2))
          : y > edges.bottom - EDGE
            ? Math.min(FASTEST, Math.ceil((y - edges.bottom + EDGE) / 2))
            : 0
      if (by !== 0) {
        const before = box.scrollTop
        box.scrollTop += by
        if (box.scrollTop !== before) place()
      }
      frame = requestAnimationFrame(tick)
    }

    const move = (event: PointerEvent) => {
      if (drag === null || event.pointerId !== drag.pointer) return
      drag.at = { x: event.clientX, y: event.clientY }
      if (!drag.drawing) {
        const from = inContent(event.clientX, event.clientY)
        if (Math.hypot(from.x - drag.start.x, from.y - drag.start.y) < SLACK) return
        drag.drawing = true
        document.body.classList.add('select-none')
        window.getSelection()?.removeAllRanges()
        frame = requestAnimationFrame(tick)
      }
      place()
    }

    const end = () => {
      cancelAnimationFrame(frame)
      window.removeEventListener('pointermove', move)
      window.removeEventListener('pointerup', up)
      window.removeEventListener('pointercancel', up)
      document.body.classList.remove('select-none')
      setDrawn(null)
    }

    const up = (event: PointerEvent) => {
      if (drag === null || event.pointerId !== drag.pointer) return
      const done = drag
      drag = null
      end()
      // The keyboard goes on from the first file taken: the arrows walk
      // from it, Escape lets the files go.
      if (!done.drawing || done.first === null) return
      for (const item of box.querySelectorAll<HTMLElement>('[data-file-key]')) {
        if (item.dataset.fileKey !== done.first) continue
        item.querySelector<HTMLElement>('[data-file-open]')?.focus({ preventScroll: true })
        break
      }
    }

    const down = (event: PointerEvent) => {
      if (event.button !== 0 || event.pointerType === 'touch') return
      if (!(event.target instanceof Element) || event.target.closest(NOT_HERE) !== null) return
      const keep =
        event.ctrlKey || event.metaKey || event.shiftKey ? new Set(was()) : new Set<string>()
      drag = {
        pointer: event.pointerId,
        start: inContent(event.clientX, event.clientY),
        at: { x: event.clientX, y: event.clientY },
        keep,
        drawing: false,
        took: [...keep].join('\n'),
        first: null,
      }
      window.addEventListener('pointermove', move)
      window.addEventListener('pointerup', up)
      window.addEventListener('pointercancel', up)
    }

    const scrolled = () => {
      if (drag?.drawing === true) place()
    }

    box.addEventListener('pointerdown', down)
    box.addEventListener('scroll', scrolled)
    return () => {
      box.removeEventListener('pointerdown', down)
      box.removeEventListener('scroll', scrolled)
      drag = null
      end()
    }
  }, [region, enabled])

  if (drawn === null) return null
  return createPortal(
    <div
      aria-hidden
      data-choice-band
      className="pointer-events-none fixed z-50 rounded-xs border border-accent bg-accent/10"
      style={{
        left: drawn.left,
        top: drawn.top,
        width: Math.max(0, drawn.right - drawn.left),
        height: Math.max(0, drawn.bottom - drawn.top),
      }}
    />,
    document.body,
  )
}
