import { useEffect, useRef, type RefObject } from 'react'

/** How far the wheel travels for one turn: under a notch of a mouse at any
 *  scale of the display, and a deliberate move of two fingers. */
const TRAVEL = 50

/** A pause this long, and the travel starts over. */
const REST = 200

/** What a line and a page of the wheel are in pixels, where a device counts
 *  in those. */
const UNIT = [1, 33, 400]

/** Whether something between `target` and `root` can still scroll that way:
 *  a day's own list takes the wheel until its end. */
function scrolls(target: EventTarget | null, root: HTMLElement, by: number): boolean {
  let at = target instanceof HTMLElement ? target : null
  while (at !== null && at !== root) {
    const room = at.scrollHeight - at.clientHeight
    if (room > 1 && /auto|scroll/.test(getComputedStyle(at).overflowY)) {
      if (by < 0 ? at.scrollTop > 0 : at.scrollTop < room - 1) return true
    }
    at = at.parentElement
  }
  return false
}

/**
 * The wheel turns what is on screen, a step at a time.
 *
 * Counted in travel rather than in events: a mouse sends one event a notch,
 * a touchpad sixty a second. `pause` is the least time between two steps, so
 * the tail of a swipe does not run a year past.
 *
 * Listened for on the box itself and not through React: a menu or a dialog
 * opened from a day is a child of it to React, and the wheel over one of
 * those is not the calendar's.
 */
export function useWheelTurns(
  box: RefObject<HTMLElement | null>,
  onTurn: (step: -1 | 1) => void,
  pause: number,
) {
  const turn = useRef(onTurn)
  useEffect(() => {
    turn.current = onTurn
  })

  useEffect(() => {
    const element = box.current
    if (element === null) return
    let travelled = 0
    let last = 0
    let turned = -Infinity

    const onWheel = (event: WheelEvent) => {
      // With Ctrl it is a zoom, with Shift a move sideways.
      if (event.ctrlKey || event.shiftKey || event.deltaY === 0) return
      if (scrolls(event.target, element, event.deltaY)) return
      const by = event.deltaY * (UNIT[event.deltaMode] ?? 1)
      const now = event.timeStamp
      if (now - last > REST || Math.sign(by) !== Math.sign(travelled)) travelled = 0
      last = now
      if (now - turned < pause) return
      travelled += by
      if (Math.abs(travelled) < TRAVEL) return
      travelled = 0
      turned = now
      turn.current(by < 0 ? -1 : 1)
    }

    element.addEventListener('wheel', onWheel, { passive: true })
    return () => element.removeEventListener('wheel', onWheel)
  }, [box, pause])
}
