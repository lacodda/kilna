import { useSyncExternalStore, type PointerEvent as ReactPointerEvent } from 'react'

/*
 * A picture of the Files tab carried onto the cover in the card's header,
 * and made the work's cover there (v0.189).
 *
 * Pointer events, not HTML5 drag-and-drop, for the reason ColumnResizeHandle
 * gives: a desktop shell that takes file drops never lets a `dragstart`
 * reach the page. A press on a picture becomes a carry once the pointer has
 * moved a few pixels - less is a click, which opens the picture - and the
 * carry ends where the pointer is let go: on the cover of the same work it
 * makes the picture the cover, anywhere else it is put down unused. Escape
 * puts it down too.
 *
 * The state is a module's, not a component's: the tile the carry starts on
 * and the cover it ends on are far apart in the tree - the header above the
 * tabs, the tab inside the card - and both read it.
 */

/** A picture being carried. */
export interface Carried {
  workId: string
  name: string
  path: string
  /** Make it the work's cover. */
  wear: () => void
}

export interface Carry {
  carried: Carried | null
  /** Where the pointer is, for the picture drawn under it. */
  x: number
  y: number
  /** Whether letting go now would make it the cover. */
  over: boolean
}

/** The attribute that marks a work's cover as the place a picture of that
 *  work is let go on: its value is the work's id. */
export const COVER_DROP = 'data-cover-drop'

/** How far the pointer moves before a press is a carry and not a click. */
const DEADZONE = 6

const RESTING: Carry = { carried: null, x: 0, y: 0, over: false }
let carry: Carry = RESTING
const listeners = new Set<() => void>()
// A carry just ended: the click the press ends in opens nothing.
let justEnded = false

function publish(next: Carry) {
  carry = next
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** Whether the point lies on the cover of the work. */
function onCover(x: number, y: number, workId: string): boolean {
  const under = document.elementFromPoint(x, y)?.closest(`[${COVER_DROP}]`)
  return under?.getAttribute(COVER_DROP) === workId
}

/**
 * Watch a press on a picture: moved far enough, it is carried until it is
 * let go. Only the main button of a mouse or a pen - a touch scrolls.
 */
export function pressPicture(event: ReactPointerEvent, carried: Carried): void {
  if (event.button !== 0 || event.pointerType === 'touch') return
  // No native drag of the picture, and no text selected along the way: the
  // carry is the only thing the press does until it is let go. That also
  // keeps the press from focusing the tile, so it is focused by hand - a
  // click on a tile leaves the keyboard on it, as on any other.
  event.preventDefault()
  if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus({ preventScroll: true })
  const fromX = event.clientX
  const fromY = event.clientY
  let carrying = false

  const move = (moved: PointerEvent) => {
    if (!carrying) {
      if (Math.hypot(moved.clientX - fromX, moved.clientY - fromY) < DEADZONE) return
      carrying = true
    }
    publish({
      carried,
      x: moved.clientX,
      y: moved.clientY,
      over: onCover(moved.clientX, moved.clientY, carried.workId),
    })
  }
  const stop = () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', letGo)
    window.removeEventListener('pointercancel', stop)
    window.removeEventListener('keydown', escape, true)
    if (carrying) {
      justEnded = true
      setTimeout(() => {
        justEnded = false
      }, 0)
    }
    publish(RESTING)
  }
  const letGo = (up: PointerEvent) => {
    const wear = carrying && onCover(up.clientX, up.clientY, carried.workId)
    stop()
    if (wear) carried.wear()
  }
  const escape = (key: KeyboardEvent) => {
    if (key.key !== 'Escape' || !carrying) return
    key.stopPropagation()
    stop()
  }

  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', letGo)
  window.addEventListener('pointercancel', stop)
  window.addEventListener('keydown', escape, true)
}

/** Whether the press that is ending was a carry: its click opens nothing. */
export function carryJustEnded(): boolean {
  return justEnded
}

/** The carry as it stands, for what draws it. */
export function useCarry(): Carry {
  return useSyncExternalStore(subscribe, () => carry)
}
