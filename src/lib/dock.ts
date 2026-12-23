import { useSyncExternalStore } from 'react'

/**
 * The dock: the column at the right of every screen where the tools stand
 * (v1.29, ADR 0186). Which tool it shows, whether it is open and how wide -
 * on the machine and not on the space, for the reason the rail's width is:
 * how much room a tool takes is a habit of the person at this screen.
 */
export interface DockState {
  open: boolean
  /** The tool last shown; null until one was opened here. */
  tool: string | null
  width: number
  /**
   * Whether it lies over the screen rather than beside it: a narrow window
   * has no room for both. Measured, never stored.
   */
  over: boolean
}

const STORAGE_KEY = 'kilna.dock'

/** Room for a conversation and no less than a composer needs. */
export const DOCK_WIDTH = { usual: 440, least: 360, most: 960 }

/** What a screen still reads well at, a little under what the narrowest window
 *  kilna allows leaves it: with less than this, the dock lies over it. */
const SCREEN_NEEDS = 680

export const heldWidth = (width: number): number =>
  Math.round(Math.min(DOCK_WIDTH.most, Math.max(DOCK_WIDTH.least, width)))

/** Whether a dock this wide lies over the screen, in an area `room` wide.
 *  An area nobody has measured yet has room for both. */
export const liesOver = (room: number, width: number): boolean =>
  room > 0 && room - width < SCREEN_NEEDS

function stored(): DockState {
  const usual = { open: false, tool: null, width: DOCK_WIDTH.usual, over: false }
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (typeof kept !== 'object' || kept === null) return usual
    const { open, tool, width } = kept as Record<string, unknown>
    return {
      open: open === true,
      tool: typeof tool === 'string' ? tool : null,
      width: typeof width === 'number' && Number.isFinite(width) ? heldWidth(width) : usual.width,
      over: false,
    }
  } catch {
    // Storage refused, or not ours to read: the dock is as it is at first.
    return usual
  }
}

let state: DockState | null = null
const listeners = new Set<() => void>()

const read = (): DockState => (state ??= stored())

function change(next: Partial<DockState>): void {
  const before = read()
  state = { ...before, ...next }
  if (next.over === undefined) {
    const { open, tool, width } = state
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ open, tool, width }))
    } catch {
      // Not stored is not "not applied".
    }
  }
  listeners.forEach((hear) => hear())
}

const subscribe = (hear: () => void) => {
  listeners.add(hear)
  return () => {
    listeners.delete(hear)
  }
}

export const useDock = (): DockState => useSyncExternalStore(subscribe, read)

export const openTool = (tool: string): void => change({ open: true, tool })
export const closeDock = (): void => change({ open: false })
/** Open on the tool shown last - or put away. */
export const toggleDock = (): void => change({ open: !read().open })
/** A press on a tool's own button: that tool, or away when it is the one. */
export const toggleTool = (tool: string): void => {
  const { open, tool: shown } = read()
  change({ open: !(open && shown === tool), tool })
}
export const widenDock = (width: number): void => change({ width: heldWidth(width) })
export const layDock = (over: boolean): void => {
  if (read().over !== over) change({ over })
}
/** Before going to a screen: a dock beside it stays, one over it goes. */
export const clearTheWay = (): void => {
  if (read().over) closeDock()
}

/** For the tests: read storage again, as a start does. */
export const forgetDock = (): void => {
  state = null
}
