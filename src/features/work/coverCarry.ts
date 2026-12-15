import { useSyncExternalStore, type PointerEvent as ReactPointerEvent } from 'react'
import { dragOut } from '@/lib/dragOut'

/*
 * A file of the Files tab carried across the window (v0.189, v0.202): a
 * picture onto the cover in the card's header, made the work's cover there;
 * any file onto a folder of the work's, moved into it; and past the
 * window's edge, out of it - to a folder of the system's file manager, an
 * editor's timeline, a chat - with the files chosen with it.
 *
 * Pointer events, not HTML5 drag-and-drop, for the reason ColumnResizeHandle
 * gives: a desktop shell that takes file drops never lets a `dragstart`
 * reach the page. A press on a file becomes a carry once the pointer has
 * moved a few pixels - less is a click, which opens the file - and the
 * carry ends where the pointer is let go: on the cover or a folder that
 * takes it, it does what that place does; anywhere else it is put down
 * unused. Escape puts it down too. Past the window's edge it is the
 * system's drag from then on: inside the window a file moves within kilna,
 * out of it it goes to other programs.
 *
 * The state is a module's, not a component's: the tile the carry starts on
 * and the cover it ends on are far apart in the tree - the header above the
 * tabs, the tab inside the card - and both read it.
 */

/** A file being carried. */
export interface Carried {
  workId: string
  name: string
  path: string
  /** Drawn by its picture: a picture of the work. */
  picture: boolean
  /** How many files go with the press: the one, or every one chosen. */
  count: number
  /** Make it the work's cover: for a picture that can be one. */
  wear?: () => void
  /** Move it, and what was chosen with it, into a folder inside the work's,
   *  `''` its top: for files that can move. */
  into?: (folder: string) => void
}

export interface Carry {
  carried: Carried | null
  /** Where the pointer is, for the file drawn under it. */
  x: number
  y: number
  /** Whether letting go now would make it the cover. */
  over: boolean
  /** The folder letting go now would move it into, if any. */
  folder: string | null
}

/** The attribute that marks a work's cover as the place a picture of that
 *  work is let go on: its value is the work's id. */
export const COVER_DROP = 'data-cover-drop'

/** The attribute that marks a folder of the work's as a place its files are
 *  let go on (v0.202): its value is the folder inside the work's, `''` the
 *  top. */
export const FOLDER_DROP = 'data-folder-drop'

/** How far the pointer moves before a press is a carry and not a click. */
const DEADZONE = 6

const RESTING: Carry = { carried: null, x: 0, y: 0, over: false, folder: null }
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

/** The folder of the work's under the point, if any. */
function onFolder(x: number, y: number): string | null {
  const under = document.elementFromPoint(x, y)?.closest(`[${FOLDER_DROP}]`)
  return under?.getAttribute(FOLDER_DROP) ?? null
}

/** Whether a point lies outside the window: where a carry hands over to the
 *  system's drag. */
function outside(x: number, y: number): boolean {
  return x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight
}

/** Where the carry would land at a point: the cover, a folder, or nowhere. */
function landing(carried: Carried, x: number, y: number): Pick<Carry, 'over' | 'folder'> {
  const over = carried.wear !== undefined && onCover(x, y, carried.workId)
  const folder = !over && carried.into !== undefined ? onFolder(x, y) : null
  return { over, folder }
}

/** A file pressed: what it is carried as inside the window, and what goes
 *  out of the window when the press leaves it. */
export interface Pressed {
  carried?: Carried
  /** The files that go out of the window: this one, or every file chosen
   *  with it. None keeps the press inside the window. */
  out?: readonly string[]
}

/**
 * Watch a press on a picture: moved far enough, it is carried until it is
 * let go. Only the main button of a mouse or a pen - a touch scrolls.
 */
export function pressPicture(event: ReactPointerEvent, carried: Carried): void {
  pressFile(event, { carried })
}

/**
 * Watch a press on a file: moved far enough, it is carried until it is let
 * go, or until it leaves the window and goes out of it (v0.202). Only the
 * main button of a mouse or a pen.
 */
export function pressFile(event: ReactPointerEvent, { carried, out }: Pressed): void {
  if (carried === undefined) return
  if (event.button !== 0 || event.pointerType === 'touch') return
  // No native drag of the file, and no text selected along the way: the
  // carry is the only thing the press does until it is let go. That also
  // keeps the press from focusing the tile, so it is focused by hand - a
  // click on a tile leaves the keyboard on it, as on any other.
  event.preventDefault()
  if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus({ preventScroll: true })
  const held = carried
  const fromX = event.clientX
  const fromY = event.clientY
  let carrying = false

  function stop() {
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
  function move(moved: PointerEvent) {
    if (!carrying) {
      if (Math.hypot(moved.clientX - fromX, moved.clientY - fromY) < DEADZONE) return
      carrying = true
    }
    if (outside(moved.clientX, moved.clientY)) {
      // Past the edge: the press is the system's from here on.
      stop()
      if (out !== undefined && out.length > 0) {
        void dragOut(out, held.picture ? held.path : undefined)
      }
      return
    }
    publish({
      carried: held,
      x: moved.clientX,
      y: moved.clientY,
      ...landing(held, moved.clientX, moved.clientY),
    })
  }
  function letGo(up: PointerEvent) {
    const landed = carrying ? landing(held, up.clientX, up.clientY) : RESTING
    stop()
    if (landed.over) held.wear?.()
    else if (landed.folder !== null) held.into?.(landed.folder)
  }
  function escape(key: KeyboardEvent) {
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
