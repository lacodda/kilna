import { useCallback, useEffect, useState, type Dispatch, type SetStateAction } from 'react'
import { useLocation, useNavigationType, type Location } from 'react-router'
import { openWorkId } from '@/lib/route'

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
 * fresh, as before.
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
}

/** The state to navigate with for a jump. */
export const JUMP: Arrival = { jumped: true }

const KEY = 'kilna.trail'
/** Entries kept for the session: an afternoon's walking, many times over. */
const KEPT = 300

const entries = new Map<string, Entry>()
/** A screen's own state, per entry, in memory only. */
const views = new Map<string, Map<string, unknown>>()
let loaded = false
let saving: ReturnType<typeof setTimeout> | undefined

/**
 * The entry the window last stood on, once it was drawn: what the next entry
 * is opened from. Written when a move is committed rather than while it
 * renders, so a render that is thrown away moves nothing. One per window, as
 * the history is.
 */
let committed: { key: string; path: string } | null = null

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
  } catch {
    // A trail that cannot be read is a trail that starts now: every way back
    // is then the catalogue, which is where it led before v0.194.
  }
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
  saving = setTimeout(() => {
    saving = undefined
    while (entries.size > KEPT) {
      const oldest = entries.keys().next().value
      if (oldest === undefined) break
      entries.delete(oldest)
      views.delete(oldest)
    }
    try {
      sessionStorage.setItem(KEY, JSON.stringify([...entries]))
    } catch {
      // Storage full or blocked: the trail holds in memory and is lost on a
      // reload, which loses nothing that was not lost before.
    }
  }, 250)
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
  committed = null
  loaded = false
  try {
    sessionStorage.removeItem(KEY)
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
  const { jumped } = arrivalOf(location.state)
  const before = previous === null ? undefined : entries.get(previous.key)
  let entry: Entry
  if (previous !== null && type === 'PUSH') {
    const work = openWorkId(location.pathname)
    const sameWork = work !== undefined && openWorkId(previous.path.split('?')[0] ?? '') === work
    entry =
      sameWork && before !== undefined
        ? // Another tab of the same work: the card still came from where
          // the work was opened, one step further on.
          { path, from: before.from, jumped: before.jumped, depth: before.depth + 1, scroll: {} }
        : { path, from: previous, jumped: jumped === true, depth: 0, scroll: {} }
    if (before !== undefined) before.left = path
  } else if (previous !== null && type === 'REPLACE') {
    // Changed in place - a tab, a redirect: where it came from stays.
    entry = {
      path,
      from: before?.from,
      jumped: before?.jumped === true || jumped === true,
      depth: before?.depth ?? 0,
      scroll: {},
    }
  } else {
    // The first entry, or one whose story this session never saw.
    entry = { path, jumped: jumped === true, depth: 0, scroll: {} }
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
  }, [location])
}

/** The way back from an entry: where to, and how many steps of the history. */
export interface WayBack {
  path: string
  steps: number
}

/**
 * Where "back" leads from the entry `key`: the place it was opened from, as
 * a step back through the history. Nothing for an entry opened by a jump or
 * one whose story the trail does not know: the way back from there is the
 * catalogue, as a step forward.
 */
export function wayBack(key: string): WayBack | undefined {
  const entry = entryOf(key)
  if (entry === undefined || entry.jumped === true || entry.from === undefined) return undefined
  return { path: entry.from.path, steps: entry.depth + 1 }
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
 * How long a box keeps trying to get back to where it was, while what it
 * holds is still being drawn: long enough for a list's rows to arrive from
 * a slow disk, short enough never to fight a reader for the scrollbar.
 */
const RESTORING_MS = 2000

/**
 * Keeps a scrolling box's place on the entry it is drawn for, and puts it
 * back there when the entry is come back to. Hand the returned callback to
 * the box as its ref - the viewport of a `ScrollArea`, `Pane` or `Scroll`.
 *
 * Coming back, the box is scrolled to where it stood, again on each frame
 * while its content is still arriving and falls short, until it gets there,
 * the reader takes the scroll, or two seconds pass. The row the entry was
 * left by - one carrying `data-goes` with the address it leads to - is then
 * marked `data-left`, and brought into view if it is not.
 */
export function useKeptScroll(name: string): (node: HTMLElement | null) => void {
  const { key } = useLocation()
  const [node, setNode] = useState<HTMLElement | null>(null)

  useEffect(() => {
    if (node === null) return
    const entry = entryOf(key)
    const target = entry?.scroll[name]
    const left = entry?.left
    // Nothing to get back to unless the box was scrolled or left by a row.
    let restoring =
      (target !== undefined && (target.top > 0 || target.left > 0)) || left !== undefined
    let marked = left === undefined
    let frame = 0
    const started = performance.now()
    unmark(node)

    const stop = () => {
      restoring = false
      cancelAnimationFrame(frame)
    }
    const step = () => {
      if (!restoring) return
      let there = true
      if (target !== undefined) {
        node.scrollTop = target.top
        node.scrollLeft = target.left
        there =
          Math.abs(node.scrollTop - target.top) <= 1 && Math.abs(node.scrollLeft - target.left) <= 1
      }
      if (!marked && left !== undefined && there)
        marked = markLeft(node, left, target === undefined)
      if ((there && marked) || performance.now() - started > RESTORING_MS) stop()
      else frame = requestAnimationFrame(step)
    }
    const onScroll = () => {
      // The box's own moves on the way back are not the reader's: a list
      // half drawn would write down where it fell short.
      if (restoring) return
      keepScroll(key, name, { top: node.scrollTop, left: node.scrollLeft })
    }
    // The reader taking the scroll ends the way back where it is.
    const taken = () => {
      if (restoring) stop()
    }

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

const TAKING = ['wheel', 'pointerdown', 'keydown', 'touchstart'] as const

/** Whether `goes`, an address a row leads to, is the one `left` went to. */
export function leadsTo(goes: string, left: string): boolean {
  return left === goes || left.startsWith(`${goes}/`) || left.startsWith(`${goes}?`)
}

function unmark(box: HTMLElement): void {
  for (const marked of box.querySelectorAll('[data-left]')) marked.removeAttribute('data-left')
}

/** Marks the row the entry was left by; whether it was found among the drawn. */
function markLeft(box: HTMLElement, left: string, reveal: boolean): boolean {
  const row = [...box.querySelectorAll<HTMLElement>('[data-goes]')].find((candidate) =>
    leadsTo(candidate.dataset.goes ?? '', left),
  )
  if (row === undefined) return false
  row.setAttribute('data-left', '')
  // A box put back where it stood shows what it showed; one with no place
  // kept - a list come back to unscrolled, or re-sorted - is brought to the
  // row.
  if (reveal) row.scrollIntoView({ block: 'nearest' })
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
    // when it has one, the screen's when it does not.
    const kept = views.get(key)
    current = { key, value: kept?.has(name) === true ? (kept.get(name) as T) : held.value }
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
