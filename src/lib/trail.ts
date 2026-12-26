import {
  useCallback,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  useSyncExternalStore,
  type Dispatch,
  type SetStateAction,
} from 'react'
import {
  useLocation,
  useNavigate,
  useNavigationType,
  type Location,
  type NavigateFunction,
} from 'react-router'
import { openWorkId } from '@/lib/route'
import { enterSpace, fromSpace, keepInSpace, spaceKept } from '@/lib/spaceStore'

/**
 * What the window keeps of each entry of its history (v0.194, ADR 0114).
 *
 * A screen is taken down when it is left: the next one is drawn in its box,
 * and every `useState` of the old one dies with it. So until v0.194 coming
 * back was arriving somewhere new: the catalogue stood at its top, the
 * calendar on this month, a card's way back led to the catalogue whatever it
 * had been opened from. What a screen should find again on the way back now
 * belongs to the entry of the history it was drawn for, not to the screen:
 * where the entry was opened from, how far each of its lists was scrolled,
 * which row it was left by, and the screen's own state - a day, a grouping, a
 * filter.
 *
 * An entry is named by the router's key for it, which the history keeps for
 * as long as the entry exists. The trail itself is kept for the session, so a
 * window reloaded in place still knows where each of its entries came from;
 * a screen's own state is kept in memory only, and a reload starts screens
 * fresh, as before. The entry the window stands on, and the last one of each
 * screen, are kept for the space as well (v0.245, ADR 0141): kilna started
 * again opens where it was closed.
 */
export interface Entry {
  /** The address, path and query. */
  path: string
  /** The entry this one was opened from, when it was opened from a place. */
  from?: { key: string; path: string }
  /**
   * Opened by a jump rather than from a place: the search, a notice, a link
   * from outside the window. The way back from a jump is the catalogue.
   */
  jumped?: boolean
  /**
   * Steps taken inside one work since it was opened. A tab is changed in
   * place, but a link from one tab to another of the same work may still add
   * an entry; the way back walks past them all in one go.
   */
  depth: number
  /** The address this entry was left for, by a step forward. */
  left?: string
  /**
   * The list on the entry it was opened from that the work was opened out
   * of, by the name its container carries in `data-list` (v0.196): the
   * calendar's month or its queue, the catalogue's rows. Its neighbours are
   * walked through that list.
   */
  list?: string
  /**
   * Started fresh from the rail (v0.197): the screen's lit entry pressed
   * again. Nothing the session kept for the screen is read back into it.
   */
  fresh?: boolean
  /**
   * Come back to after a restart (v0.245): where it was opened from is known
   * by its address, and no step of this window's history leads there.
   */
  far?: boolean
  /** How far each of the entry's scrolling boxes was scrolled, by name. */
  scroll: Record<string, Scrolled>
}

export interface Scrolled {
  top: number
  left: number
}

/** What a navigation hands the entry it makes. */
export interface Arrival {
  /** The entry is a jump: see `Entry.jumped`. */
  jumped?: boolean
  /**
   * The entry carries on from this one, the last its screen stood on
   * (v0.197): the rail going back to a screen finds it as it was left.
   */
  resume?: string
  /** The entry starts its screen afresh: see `Entry.fresh`. */
  fresh?: boolean
}

/** The state to navigate with for a jump. */
export const JUMP: Arrival = { jumped: true }

const KEY = 'kilna.trail'
const LAST_KEY = 'kilna.trail.last'
const STEPS_KEY = 'kilna.trail.steps'
/** Entries kept for the session: an afternoon's walking, many times over. */
const KEPT = 300

const entries = new Map<string, Entry>()
/** A screen's own state, per entry, in memory only. */
const views = new Map<string, Map<string, unknown>>()

/**
 * What a screen's own state is named with in front, for it to go with a walk
 * (v0.235): the next work of a list is another card, drawn anew, and what was
 * chosen for going through the list - the constructor on the whole window -
 * would be chosen again on each.
 */
export const WALKED = 'walk.'
let loaded = false
let saving: ReturnType<typeof setTimeout> | undefined

/**
 * The entry the window last stood on, once it was drawn: what the next entry
 * is opened from. Written when a move is committed rather than while it
 * renders, so a render that is thrown away moves nothing. One per window, as
 * the history is.
 */
let committed: { key: string; path: string } | null = null

/**
 * The lists each entry drew, in the order they showed them, by the list's
 * name (v0.196): what a card opened from one walks through. In memory only,
 * and for the entries kept.
 */
const orders = new Map<string, Map<string, readonly string[]>>()

/** The list the last click or key on the open entry landed in. */
let touched: { key: string; list: string } | null = null

/**
 * The last entry the window stood on for each screen, by the first part of
 * its address (v0.197): where the rail goes back to. Kept for the session
 * with the trail.
 */
const lastOf = new Map<string, string>()

/**
 * How many times each screen was started fresh from the rail: the screen
 * is drawn anew each time, so nothing it held in its own state outlives the
 * press.
 */
const generations = new Map<string, number>()

/** The screen an address belongs to: the first part of its path. */
const screenOf = (path: string) => path.split('?')[0]?.split('/')[1] ?? ''

/** What a space keeps of the trail, for the next time kilna is started. */
interface Left {
  /** The entry the window stood on. */
  here: string
  /** That entry, the ones it was opened from, and the last of each screen. */
  entries: [string, Entry][]
  /** The last entry of each screen, by the first part of its address. */
  last: [string, string][]
}

const LEFT = 'trail'

const isPairs = (value: unknown, second: (value: unknown) => boolean): boolean =>
  Array.isArray(value) &&
  value.every((item) => Array.isArray(item) && typeof item[0] === 'string' && second(item[1]))

function isLeft(value: unknown): value is Left {
  if (typeof value !== 'object' || value === null) return false
  const candidate = value as Partial<Left>
  return (
    typeof candidate.here === 'string' &&
    isPairs(candidate.entries, isEntry) &&
    isPairs(candidate.last, (key) => typeof key === 'string')
  )
}

/** Writes down, for the space, where the window stands in it. */
function keepLeft(): void {
  // Standing at the way in, the window is on its way to the place kept.
  if (committed === null || committed.path === '/' || spaceKept() === undefined) return
  const held = new Set(lastOf.values())
  // Where the open entry was opened from, and what that was opened from: the
  // way back, and what the rail lights.
  let at: string | undefined = committed.key
  for (let hops = 0; at !== undefined && hops < 10; hops += 1) {
    held.add(at)
    at = entries.get(at)?.from?.key
  }
  const kept = [...held].flatMap((key): [string, Entry][] => {
    const entry = entries.get(key)
    return entry === undefined ? [] : [[key, entry]]
  })
  keepInSpace(LEFT, { here: committed.key, entries: kept, last: [...lastOf] } satisfies Left)
}

/**
 * The window opens in a space: what is kept is kept for it from here on, and
 * what it kept last time is taken up. Asked by the app on each drawing, and
 * done once: going into another space is `useOpenSpace`'s.
 */
export function startIn(id: string): void {
  if (spaceKept() !== undefined) return
  enterSpace(id)
  takeUp()
}

/**
 * Takes up the trail the space was left with: the rail goes back to each
 * screen as it was left there, whatever happened to the window since. What
 * this window already knows stands.
 */
export function takeUp(): void {
  load()
  const left = fromSpace(LEFT, isLeft)
  if (left === undefined) return
  for (const [key, entry] of left.entries) {
    // The way in has the key every window's first entry has, and is no place.
    if ((entries.get(key)?.path ?? '/') === '/') entries.set(key, entry)
  }
  for (const [screen, key] of left.last) if (!lastOf.has(screen)) lastOf.set(screen, key)
}

/** Where the window stood in the space when kilna was closed: its address,
 *  and what to navigate with for it to be found as it was. */
export function placeLeft(): Door | undefined {
  const left = fromSpace(LEFT, isLeft)
  const entry = left?.entries.find(([key]) => key === left.here)?.[1]
  return left === undefined || entry === undefined
    ? undefined
    : { to: entry.path, state: { resume: left.here } }
}

function load(): void {
  if (loaded) return
  loaded = true
  try {
    const raw = sessionStorage.getItem(KEY)
    if (raw === null) return
    const parsed: unknown = JSON.parse(raw)
    if (!Array.isArray(parsed)) return
    for (const item of parsed) {
      if (Array.isArray(item) && typeof item[0] === 'string' && isEntry(item[1])) {
        entries.set(item[0], item[1])
      }
    }
    const walked: unknown = JSON.parse(sessionStorage.getItem(STEPS_KEY) ?? 'null')
    if (isSteps(walked)) steps = walked
    const last: unknown = JSON.parse(sessionStorage.getItem(LAST_KEY) ?? '[]')
    if (!Array.isArray(last)) return
    for (const item of last) {
      if (Array.isArray(item) && typeof item[0] === 'string' && typeof item[1] === 'string') {
        lastOf.set(item[0], item[1])
      }
    }
  } catch {
    // A trail that cannot be read is a trail that starts now: every way back
    // is then the catalogue, which is where it led before v0.194.
  }
}

function isSteps(value: unknown): value is Steps {
  if (typeof value !== 'object' || value === null) return false
  const candidate = value as Partial<Steps>
  return (
    Array.isArray(candidate.keys) &&
    candidate.keys.every((key) => typeof key === 'string') &&
    typeof candidate.at === 'number' &&
    typeof candidate.floor === 'number'
  )
}

function isEntry(value: unknown): value is Entry {
  if (typeof value !== 'object' || value === null) return false
  const candidate = value as Partial<Entry>
  return (
    typeof candidate.path === 'string' &&
    typeof candidate.depth === 'number' &&
    typeof candidate.scroll === 'object' &&
    candidate.scroll !== null
  )
}

/** Kept a moment later rather than on every scroll event. */
function save(): void {
  if (saving !== undefined) return
  saving = setTimeout(write, 250)
}

/** Writes down now what waits to be, when the window or the space is left. */
function flush(): void {
  if (saving === undefined) return
  clearTimeout(saving)
  write()
}

function write(): void {
  saving = undefined
  // The oldest go first - but not the last a screen stood on, which the
  // rail goes back to however long ago it was.
  const held = new Set(lastOf.values())
  for (const key of [...entries.keys()]) {
    if (entries.size <= KEPT) break
    if (held.has(key)) continue
    entries.delete(key)
    views.delete(key)
    orders.delete(key)
  }
  try {
    sessionStorage.setItem(KEY, JSON.stringify([...entries]))
    sessionStorage.setItem(LAST_KEY, JSON.stringify([...lastOf]))
    sessionStorage.setItem(STEPS_KEY, JSON.stringify(steps))
  } catch {
    // Storage full or blocked: the trail holds in memory and is lost on a
    // reload, which loses nothing that was not lost before.
  }
  keepLeft()
}

/**
 * Forgets the whole trail. For tests: each starts a window of its own, whose
 * first entry has the same key as every other's first.
 */
export function forgetTrail(): void {
  clearTimeout(saving)
  saving = undefined
  entries.clear()
  views.clear()
  orders.clear()
  lastOf.clear()
  generations.clear()
  touched = null
  committed = null
  steps = STANDING
  loaded = false
  try {
    sessionStorage.removeItem(KEY)
    sessionStorage.removeItem(LAST_KEY)
    sessionStorage.removeItem(STEPS_KEY)
  } catch {
    // Nothing kept to forget.
  }
}

const pathOf = (location: Pick<Location, 'pathname' | 'search'>) =>
  location.pathname + location.search

function arrivalOf(state: unknown): Arrival {
  return typeof state === 'object' && state !== null ? (state as Arrival) : {}
}

/** The entry named `key`, if the trail knows it. */
function entryOf(key: string): Entry | undefined {
  load()
  return entries.get(key)
}

interface Place {
  key: string
  path: string
}

/**
 * What the screens of one entry were left with goes on to the next: all of it
 * from tab to tab of one work, which is one card (v1.38), and only what is
 * named for a walk to the next work of a list (v0.235).
 */
function carryViews(from: string, to: string, named = ''): void {
  const carried = [...(views.get(from) ?? [])].filter(([name]) => name.startsWith(named))
  if (carried.length > 0) views.set(to, new Map(carried))
}

/**
 * Writes down the entry the window has just arrived at.
 *
 * Called while rendering, before anything on the new screen reads it, so the
 * way back is right on the first frame rather than a frame later. It is
 * idempotent: an entry already written is left as it is, so a render that
 * runs twice or is thrown away writes nothing twice.
 */
function arrive(
  location: Pick<Location, 'key' | 'pathname' | 'search' | 'state'>,
  type: 'POP' | 'PUSH' | 'REPLACE',
  previous: Place | null,
): Entry {
  load()
  const known = entries.get(location.key)
  if (known !== undefined) return known

  const path = pathOf(location)
  const { jumped, resume, fresh } = arrivalOf(location.state)
  const before = previous === null ? undefined : entries.get(previous.key)
  const resumed = resume === undefined ? undefined : entries.get(resume)
  let entry: Entry
  if (previous !== null && type === 'PUSH' && resumed !== undefined && resume !== undefined) {
    // Back to a screen from the rail (v0.197): as the entry it was left on
    // stood - its lists scrolled, the row it was left by, its own state.
    entry = {
      path,
      // Into another space (v0.236) there is no place here to lead back to.
      ...(jumped === true ? { jumped } : { from: previous }),
      depth: 0,
      left: resumed.left,
      scroll: { ...resumed.scroll },
    }
    const held = views.get(resume)
    if (held !== undefined) views.set(location.key, new Map(held))
    if (before !== undefined) before.left = path
  } else if (type === 'REPLACE' && resumed !== undefined && resume !== undefined) {
    // kilna started again where it was closed (v0.245): the entry as it
    // stood, opened from where it was - which this history has no step to.
    entry = { ...resumed, path, depth: 0, far: true, scroll: { ...resumed.scroll } }
  } else if (previous !== null && type === 'PUSH') {
    const work = openWorkId(location.pathname)
    const sameWork = work !== undefined && openWorkId(previous.path.split('?')[0] ?? '') === work
    entry =
      sameWork && before !== undefined
        ? // Another tab of the same work: the card still came from where
          // the work was opened, one step further on.
          {
            path,
            from: before.from,
            jumped: before.jumped,
            depth: before.depth + 1,
            far: before.far,
            list: before.list,
            scroll: {},
          }
        : {
            path,
            from: previous,
            jumped: jumped === true,
            depth: 0,
            list: jumped !== true && touched?.key === previous.key ? touched.list : undefined,
            scroll: {},
          }
    if (before !== undefined) before.left = path
    if (sameWork) carryViews(previous.key, location.key)
  } else if (previous !== null && type === 'REPLACE') {
    // Changed in place - a tab, a redirect, the next work of the list it
    // came from: where it came from stays, and the place it was opened
    // from now leads to where the walk has got to (v0.196).
    entry = {
      path,
      from: before?.from,
      jumped: before?.jumped === true || jumped === true,
      depth: before?.depth ?? 0,
      far: before?.far,
      list: before?.list,
      scroll: {},
    }
    const origin = before?.from === undefined ? undefined : entries.get(before.from.key)
    if (origin !== undefined) origin.left = path
    const work = openWorkId(location.pathname)
    const sameWork = work !== undefined && openWorkId(previous.path.split('?')[0] ?? '') === work
    carryViews(previous.key, location.key, sameWork ? undefined : WALKED)
  } else {
    // The first entry, or one whose story this session never saw.
    entry = { path, jumped: jumped === true, depth: 0, scroll: {} }
  }
  if (fresh === true) {
    entry.fresh = true
    const screen = screenOf(path)
    generations.set(screen, (generations.get(screen) ?? 0) + 1)
  }
  entries.set(location.key, entry)
  save()
  return entry
}

/**
 * Keeps the trail as the window moves: called once, at the top of the app,
 * above every screen that reads it.
 */
export function useTrail(): void {
  const location = useLocation()
  const type = useNavigationType()
  arrive(location, type, committed)
  useEffect(() => {
    committed = { key: location.key, path: pathOf(location) }
    // The way in to the place the window was left at is no screen.
    if (location.pathname !== '/') lastOf.set(screenOf(location.pathname), location.key)
    stepTo(location.key, type)
    save()
  }, [location, type])
  // A window closed, or an update put in, within the moment a move waits to
  // be written down.
  useEffect(() => {
    window.addEventListener('pagehide', flush)
    return () => window.removeEventListener('pagehide', flush)
  }, [])
  // Which list a work is opened out of: the one the click or the key that
  // opens it lands in. One outside every list forgets it - but not one in a
  // menu, which belongs to the row it was opened on and stands apart from it.
  useEffect(() => {
    const note = (event: Event) => {
      if (!(event.target instanceof Element) || committed === null) return
      const list = event.target.closest<HTMLElement>('[data-list]')?.dataset.list
      if (list !== undefined) touched = { key: committed.key, list }
      else if (event.target.closest('[role=menu]') === null) touched = null
    }
    document.addEventListener('click', note, true)
    document.addEventListener('keydown', note, true)
    return () => {
      document.removeEventListener('click', note, true)
      document.removeEventListener('keydown', note, true)
    }
  }, [])
}

/**
 * Publishes the order a list shows its works in, for the entry it is drawn
 * on (v0.196): a card opened out of it walks to its neighbours through it.
 * Its container carries the same name in `data-list`.
 */
export function useListOrder(name: string, workIds: readonly string[]): void {
  const { key } = useLocation()
  useEffect(() => {
    const lists = orders.get(key) ?? new Map<string, readonly string[]>()
    lists.set(name, workIds)
    orders.set(key, lists)
  }, [key, name, workIds])
}

/** Where a card stands in the list it was opened out of. */
export interface Neighbours {
  previous?: string
  next?: string
  /** Its place, from 1. */
  position: number
  total: number
}

/**
 * The works either side of `workId` in the list its entry was opened out of:
 * the list the click landed in, or the only one that entry drew. Nothing for
 * a work come to by a jump, from another work, or from a list it is not in -
 * a wrong neighbour is worse than none.
 */
export function neighboursOf(key: string, workId: string): Neighbours | undefined {
  const entry = entryOf(key)
  if (entry === undefined || entry.jumped === true || entry.from === undefined) return undefined
  const lists = orders.get(entry.from.key)
  if (lists === undefined) return undefined
  const ids =
    entry.list !== undefined
      ? lists.get(entry.list)
      : lists.size === 1
        ? lists.values().next().value
        : undefined
  if (ids === undefined || ids.length < 2) return undefined
  const index = ids.indexOf(workId)
  if (index < 0) return undefined
  return { previous: ids[index - 1], next: ids[index + 1], position: index + 1, total: ids.length }
}

/** Where a way to a screen leads, and what it hands the entry it makes. */
export interface Door {
  to: string
  state?: Arrival
}

/**
 * The way to a screen from the rail, the palette or its key (v0.197): back
 * to the entry it was last left on, as it was left, for as long as the
 * window is open. The screen the window is on, pressed again, starts
 * afresh - at its top, nothing chosen, nothing open.
 */
export function doorTo(screen: string, pathname: string): Door {
  load()
  if (screenOf(pathname) === screen) return { to: `/${screen}`, state: { fresh: true } }
  const last = lastOf.get(screen)
  const entry = last === undefined ? undefined : entries.get(last)
  if (last === undefined || entry === undefined) return { to: `/${screen}` }
  return { to: entry.path, state: { resume: last } }
}

/**
 * How many times a screen was started afresh: the screen is drawn under
 * this as its key, so a fresh start drops whatever it held.
 */
export function generationOf(screen: string): number {
  return spaces + (generations.get(screen) ?? 0)
}

/** How many times the window went into another space. */
let spaces = 0

/**
 * Into another space (v0.236): what the screens were left with named the rows
 * of the one behind - a note's address under Notes, a ticked work - so the
 * rail forgets it and every screen is drawn anew. The screen the window is on
 * is the one to go to, named here by its key: the same question of the next
 * channel is what a space is changed for. A work belongs to the list it was
 * opened from.
 */
export function leaveSpace(key: string, pathname: string): string {
  const screen = screenOf(homeOf(key, pathname))
  flush()
  lastOf.clear()
  views.clear()
  orders.clear()
  spaces += 1
  // The steps walked so far open the rows of the space behind.
  setSteps({ ...steps, floor: steps.at + 1 })
  // Spaces are opened from Settings to be worked in, not to be set up.
  return screen === '' || screen === 'settings' ? 'dashboard' : screen
}

/** Whether the entry was started afresh from the rail. */
export function isFresh(key: string): boolean {
  return entryOf(key)?.fresh === true
}

/** The way back from an entry: where to, and how many steps of the history -
 *  none when it is a step forward, `state` handed along (v0.245). */
export interface WayBack {
  path: string
  steps: number
  state?: Arrival
}

/**
 * Where "back" leads from the entry `key`: the place it was opened from, as
 * a step back through the history. Nothing for an entry opened by a jump or
 * one whose story the trail does not know: the way back from there is the
 * catalogue, as a step forward. From an entry come back to after a restart it
 * is a step forward to the same place, as it was left.
 */
export function wayBack(key: string): WayBack | undefined {
  const entry = entryOf(key)
  if (entry === undefined || entry.jumped === true || entry.from === undefined) return undefined
  if (entry.far === true) {
    return { path: entry.from.path, steps: 0, state: { resume: entry.from.key } }
  }
  return { path: entry.from.path, steps: entry.depth + 1 }
}

/** Follows a way back, or goes to the catalogue where there is none. `gone`
 *  when the place left is no more, and is not to be walked back into. */
export function follow(navigate: NavigateFunction, way: WayBack | undefined, gone = false): void {
  if (way !== undefined && way.steps > 0) void navigate(-way.steps)
  else void navigate(way?.path ?? '/catalogue', { state: way?.state, replace: gone })
}

/**
 * The entries of the window's history, in order, and the one it stands on:
 * what says whether there is a step back or forward to take (v0.245). The
 * browser keeps the history and does not say how far it goes.
 */
interface Steps {
  keys: readonly string[]
  at: number
  /** The first that belongs to the space the window is in: the steps before
   *  open the rows of another. */
  floor: number
}

const STANDING: Steps = { keys: [], at: -1, floor: 0 }
let steps = STANDING
const watching = new Set<() => void>()

function setSteps(next: Steps): void {
  steps = next
  for (const tell of watching) tell()
}

/** The window has moved to the entry `key`, by a step of `type`. */
function stepTo(key: string, type: 'POP' | 'PUSH' | 'REPLACE'): void {
  const { keys, at, floor } = steps
  if (keys[at] === key) return
  if (type === 'PUSH') {
    const upTo = [...keys.slice(0, at + 1), key]
    setSteps({ keys: upTo, at: at + 1, floor })
    return
  }
  if (type === 'REPLACE' && at >= 0) {
    setSteps({ keys: keys.with(at, key), at, floor })
    return
  }
  const there = keys.indexOf(key)
  // An entry this list never saw: it starts from there.
  setSteps(there === -1 ? { keys: [key], at: 0, floor: 0 } : { keys, at: there, floor })
}

/** Whether there is a step to take through the history by `by`, one way or
 *  the other. */
const canStep = (by: 1 | -1): boolean =>
  by === 1 ? steps.at < steps.keys.length - 1 : steps.at > steps.floor

/** The steps through the window's history there are to take, and the way to
 *  take one; a step there is none to take is not taken. */
export function useSteps(): { back: boolean; forward: boolean; step: (by: 1 | -1) => void } {
  const navigate = useNavigate()
  const back = useSyncExternalStore(watch, () => canStep(-1))
  const forward = useSyncExternalStore(watch, () => canStep(1))
  const step = useCallback(
    (by: 1 | -1) => {
      if (canStep(by)) void navigate(by)
    },
    [navigate],
  )
  return { back, forward, step }
}

function watch(tell: () => void): () => void {
  watching.add(tell)
  return () => watching.delete(tell)
}

/**
 * The place an entry belongs to, for the rail to light: the screen it was
 * opened from, followed back through any works opened from works on the
 * way. A work opened by a jump, or from nowhere the trail knows, belongs to
 * the catalogue.
 */
export function homeOf(key: string, pathname: string): string {
  let path = pathname
  let at = entryOf(key)
  // Bounded, should a trail ever loop back on itself.
  for (let hops = 0; hops < 50; hops += 1) {
    if (openWorkId(path.split('?')[0] ?? '') === undefined) return path.split('?')[0] ?? path
    if (at === undefined || at.jumped === true || at.from === undefined) return '/catalogue'
    path = at.from.path
    at = entryOf(at.from.key)
  }
  return '/catalogue'
}

/** Writes down how far one of the entry's boxes is scrolled. */
function keepScroll(key: string, name: string, scrolled: Scrolled): void {
  const entry = entryOf(key)
  if (entry === undefined) return
  entry.scroll[name] = scrolled
  save()
}

/**
 * How long a box is held to where it was, while what it holds is still being
 * drawn: long enough for a list's rows to arrive from a slow disk, short
 * enough never to fight a reader for the scrollbar.
 */
const RESTORING_MS = 2000

/**
 * Keeps a scrolling box's place on the entry it is drawn for, and puts it
 * back there when the entry is come back to. Hand the returned callback to
 * the box as its ref - the viewport of a `ScrollArea`, `Pane` or `Scroll`.
 *
 * Coming back, the box is scrolled to where it stood, again on each frame
 * while its content is still arriving and falls short. The row the entry was
 * left by - one carrying `data-goes` with the address it leads to - is then
 * marked `data-left`, and brought into view if it is not. For two seconds the
 * box is put there again each time its content grows, unless something else
 * has moved it: after a restart (v0.245) a list's first rows are drawn before
 * all that chooses them is read, and the place found among those was not the
 * one it was left on.
 *
 * A list that reads from somewhere other than its top says where with
 * `opening`: the row its `start` finds is put at the top when there is no
 * place to go back to, and again whenever `of` - what the list is of -
 * changes.
 */
export function useKeptScroll(name: string, opening?: Opening): (node: HTMLElement | null) => void {
  const { key } = useLocation()
  const [node, setNode] = useState<HTMLElement | null>(null)

  // Before the place is read below, which writes one down where there is
  // none.
  const opened = useRef<{ node: HTMLElement; of: string }>(null)
  // Ends the way back, for a list sent to a start of its own meanwhile.
  const giveUp = useRef<() => void>(null)
  const start = useEffectEvent((box: HTMLElement) => {
    giveUp.current?.()
    const row = opening?.start(box)
    box.scrollTop =
      row == null
        ? 0
        : box.scrollTop + row.getBoundingClientRect().top - box.getBoundingClientRect().top - 8
  })
  const of = opening?.of
  useEffect(() => {
    if (node === null || of === undefined) return
    const before = opened.current
    opened.current = { node, of }
    if (before?.node === node && before.of === of) return
    const entry = entryOf(key)
    const back = entry?.scroll[name] !== undefined || entry?.left !== undefined
    if (before?.node !== node && back) return
    start(node)
  }, [node, of, key, name])

  useEffect(() => {
    if (node === null) return
    const entry = entryOf(key)
    const target = entry?.scroll[name]
    const left = entry?.left
    // Nothing to get back to unless the box was scrolled or left by a row.
    let restoring =
      (target !== undefined && (target.top > 0 || target.left > 0)) || left !== undefined
    // Where the box was put, and how long its content was then; none until
    // it got there.
    let put: { top: number; height: number } | undefined
    let frame = 0
    const started = performance.now()
    unmark(node)

    // A box that stays drawn while the history moves - a list beside the
    // item it opened - stands where it stood: the new entry writes that
    // down, so the way back, and the rail, find the list where it was.
    if (target === undefined && entry !== undefined) {
      keepScroll(key, name, { top: node.scrollTop, left: node.scrollLeft })
    }

    const stop = () => {
      restoring = false
      cancelAnimationFrame(frame)
    }
    const keep = () => keepScroll(key, name, { top: node.scrollTop, left: node.scrollLeft })
    const place = () => {
      let there = true
      if (target !== undefined) {
        node.scrollTop = target.top
        node.scrollLeft = target.left
        there =
          Math.abs(node.scrollTop - target.top) <= 1 && Math.abs(node.scrollLeft - target.left) <= 1
      }
      const found = there && (left === undefined || markLeft(node, left))
      put = found ? { top: node.scrollTop, height: node.scrollHeight } : undefined
    }
    const step = () => {
      if (!restoring) return
      if (put === undefined || put.height !== node.scrollHeight) place()
      const moved = put !== undefined && Math.abs(node.scrollTop - put.top) > 1
      if (moved) taken()
      else if (performance.now() - started <= RESTORING_MS) frame = requestAnimationFrame(step)
      // Never there: the place stays kept, for the next time.
      else if (put === undefined) stop()
      else taken()
    }
    const onScroll = () => {
      // The box's own moves on the way back are not the reader's: a list
      // half drawn would write down where it fell short.
      if (!restoring) keep()
    }
    // The reader taking the scroll ends the way back where it is.
    const taken = () => {
      if (!restoring) return
      stop()
      keep()
    }
    giveUp.current = stop

    node.addEventListener('scroll', onScroll, { passive: true })
    for (const type of TAKING) node.addEventListener(type, taken, { passive: true })
    step()

    return () => {
      stop()
      node.removeEventListener('scroll', onScroll)
      for (const type of TAKING) node.removeEventListener(type, taken)
    }
  }, [node, key, name])

  return setNode
}

/** Where a list is read from when there is no place in it to go back to. */
interface Opening {
  /** What the list is of: another month is another list in the same box. */
  of: string
  /** The row to put at the top, or nothing for the top itself. */
  start: (box: HTMLElement) => HTMLElement | null
}

const TAKING = ['wheel', 'pointerdown', 'keydown', 'touchstart'] as const

/** Whether `goes`, an address a row leads to, is the one `left` went to. */
export function leadsTo(goes: string, left: string): boolean {
  return left === goes || left.startsWith(`${goes}/`) || left.startsWith(`${goes}?`)
}

function unmark(box: HTMLElement): void {
  for (const marked of box.querySelectorAll('[data-left]')) marked.removeAttribute('data-left')
}

/** Marks the row the entry was left by; whether it was found among the drawn. */
function markLeft(box: HTMLElement, left: string): boolean {
  const row = [...box.querySelectorAll<HTMLElement>('[data-goes]')].find((candidate) =>
    leadsTo(candidate.dataset.goes ?? '', left),
  )
  if (row === undefined) return false
  row.setAttribute('data-left', '')
  // A box put back where it stood shows the row it was left by, and stays;
  // one with no place kept - a list come back to unscrolled, re-sorted - or
  // left by a walk through the cards to a row out of sight (v0.196) is
  // brought to the row, by no more than it takes.
  row.scrollIntoView({ block: 'nearest' })
  return true
}

/**
 * A screen's own state, kept on the entry it is drawn for: `useState`, but
 * coming back to the entry finds the value it was left with rather than the
 * initial one. Values are kept in memory, as they are - a `Set` stays a
 * `Set` - and a reload starts them fresh.
 *
 * A screen that stays drawn while the history moves - a list beside the item
 * it opened - carries its value on to the new entry, and takes back the
 * value an entry it returns to was left with.
 */
export function useEntryState<T>(
  name: string,
  initial: T | (() => T),
): [T, Dispatch<SetStateAction<T>>] {
  const { key } = useLocation()
  const [held, setHeld] = useState<{ key: string; value: T }>(() => ({
    key,
    value: viewOf(key, name, initial),
  }))

  let current = held
  if (held.key !== key) {
    // The entry changed under a screen that stays: the entry's own value
    // when it has one, the screen's when it does not - written down for the
    // new entry, so the way back to it, or the rail, finds it there too.
    const kept = views.get(key)
    if (kept?.has(name) === true) current = { key, value: kept.get(name) as T }
    else {
      current = { key, value: held.value }
      keepView(key, name, held.value)
    }
    setHeld(current)
  }

  // As steady as `useState`'s own setter, so an effect may depend on it.
  const set = useCallback<Dispatch<SetStateAction<T>>>(
    (action) =>
      setHeld((before) => {
        const value =
          typeof action === 'function' ? (action as (value: T) => T)(before.value) : action
        keepView(before.key, name, value)
        return { key: before.key, value }
      }),
    [name],
  )

  return [current.value, set]
}

function viewOf<T>(key: string, name: string, initial: T | (() => T)): T {
  const kept = views.get(key)
  if (kept?.has(name) === true) return kept.get(name) as T
  return typeof initial === 'function' ? (initial as () => T)() : initial
}

function keepView(key: string, name: string, value: unknown): void {
  let kept = views.get(key)
  if (kept === undefined) {
    kept = new Map()
    views.set(key, kept)
  }
  kept.set(name, value)
}
