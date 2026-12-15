import { useEffect, useEffectEvent, useState, type RefObject } from 'react'
import type { DesktopDropEvent } from '@/components/ui/file-drop'
import { windowDrop } from '@/components/ui/window-drop'
import { landsOn } from '@/lib/drop'
import { isDraggingOut } from '@/lib/dragOut'

/** Where a drop is taken: on one element's box, or anywhere in the window. */
export type DropTarget = RefObject<HTMLElement | null> | 'window'

/** A point in the page's pixels. */
export interface DropPoint {
  x: number
  y: number
}

interface DropOptions {
  /** False hears nothing: a target that takes no drops for now. */
  enabled?: boolean
  /** Where files are held over the target as they move, and `null` once they
   *  leave it or land - for a target of many parts, such as the rows of a
   *  table, to light the part a drop would land on. */
  onHover?: (point: DropPoint | null) => void
}

/**
 * Files dropped from a folder onto one part of the screen: whether a drag is
 * over it now, and the paths when they are let go on it, with the point they
 * landed on in the page's pixels.
 *
 * The drop is the window's, not the element's - Tauri takes it before the
 * page does - so every target on the screen hears every drop and keeps the
 * ones that land on its own box. Until v0.172 each of seven targets put up a
 * webview listener of its own, each with its own conversion of the position
 * and its own guard for a listener still being taken down; dowel's
 * `windowDrop` is the one listener now, and this is the one way kilna reads
 * it. dowel's `FileDrop` reads it too, but draws a picker of its own - an
 * `<input type="file">`, which in a Tauri window hands over files without
 * their paths - and kilna's targets pick through the system's dialog.
 *
 */
export function useDesktopDrop(
  target: DropTarget,
  onDrop: (paths: string[], point: DropPoint) => void,
  { enabled = true, onHover }: DropOptions = {},
): boolean {
  const [over, setOver] = useState(false)

  // Read when an event arrives rather than subscribed to: a handler written
  // inline changes on every render, and subscribing again each time would
  // lose the events that land while one listener is taken down.
  const hear = useEffectEvent((event: DesktopDropEvent) => {
    // The window's own files on their way out of it (v0.202) are not a
    // drop: held over it, they light nothing, and let go on it, they are
    // taken in nowhere.
    if (isDraggingOut() && event.type !== 'leave') {
      setOver(false)
      onHover?.(null)
      return
    }
    if (event.type === 'leave') {
      setOver(false)
      onHover?.(null)
      return
    }
    const here = target === 'window' || landsOn(target.current?.getBoundingClientRect(), event)
    if (event.type === 'drop') {
      setOver(false)
      onHover?.(null)
      if (here && event.paths.length > 0) onDrop(event.paths, { x: event.x, y: event.y })
      return
    }
    setOver(here)
    onHover?.(here ? { x: event.x, y: event.y } : null)
  })

  useEffect(() => {
    if (!enabled) return
    const stop = windowDrop.subscribe((event) => hear(event))
    return () => {
      stop()
      setOver(false)
    }
  }, [enabled])

  return over
}
