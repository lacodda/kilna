import { useSyncExternalStore } from 'react'
import { fileSrc } from '@/lib/api/assets'

/*
 * What is playing (v1.33, ADR 0188). One player for the whole window, held
 * above every screen: a song goes on while the calendar is read, and a second
 * one started anywhere takes the place of the first. The element that sounds
 * is the shell's (`shell/PlayerBar`); everything else that plays - a card, a
 * take, a trial - asks here and draws what it is told.
 */

/** What a sound belongs to, and where its place on screen is. */
export interface About {
  /** The work, when it is one's: who the cloud is asked about. */
  workId?: string
  title: string
  /** The address the bar's name leads to. */
  to: string
}

/** One thing the player can play: a file on disk and how it is named. */
export interface Track {
  /** Where it is, whole: what the window loads it by. */
  path: string
  /** What it is called on screen. */
  name: string
  /** Where it lies, said dim beside the name: a folder, or "attached". */
  where: string
  /** Only the cloud holds it: it comes back before it plays. */
  away?: boolean
  /** It has a picture, drawn in a window over the screen (v1.35). */
  clip?: boolean
}

export interface Playing extends Track {
  about: About
  /** Its key in the queue, when the queue put it on (v1.34). */
  turn?: string
}

export interface PlayerState {
  /** What is loaded, playing or paused; null when nothing is. */
  track: Playing | null
  playing: boolean
  /** Whether it is on its way back from the cloud, and plays once it is here. */
  waiting: boolean
  /** Whether the window cannot play the file. */
  broken: boolean
  /** In seconds; 0 until the file says. */
  length: number
  /** From 0 to 1. */
  volume: number
  muted: boolean
  /** Whether a clip's picture is put away, and it is only heard. */
  folded: boolean
}

const STORAGE_KEY = 'kilna.player.volume'

function heard(): Pick<PlayerState, 'volume' | 'muted'> {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (typeof kept === 'object' && kept !== null) {
      const { volume, muted } = kept as Record<string, unknown>
      if (typeof volume === 'number' && volume >= 0 && volume <= 1) {
        return { volume, muted: muted === true }
      }
    }
  } catch {
    // Storage refused: as loud as the machine is.
  }
  return { volume: 1, muted: false }
}

const silent = (): PlayerState => ({
  track: null,
  playing: false,
  waiting: false,
  broken: false,
  length: 0,
  folded: false,
  ...heard(),
})

let state: PlayerState | null = null
let time = 0
let media: HTMLMediaElement | null = null
/** Where to start once the file has loaded, when not at its beginning. */
let startAt = 0
const listeners = new Set<() => void>()
const clocks = new Set<() => void>()
const enders = new Set<(track: Playing) => void>()

const read = (): PlayerState => (state ??= silent())
export const readPlaying = read

function change(next: Partial<PlayerState>): void {
  state = { ...read(), ...next }
  listeners.forEach((hear) => hear())
}

function tick(at: number): void {
  time = at
  clocks.forEach((hear) => hear())
}

const subscribeTo = (heard_: Set<() => void>) => (hear: () => void) => {
  heard_.add(hear)
  return () => {
    heard_.delete(hear)
  }
}
const subscribe = subscribeTo(listeners)
const subscribeClock = subscribeTo(clocks)

export const usePlaying = (): PlayerState => useSyncExternalStore(subscribe, read)
/** Where the sound stands, in seconds. Apart from the rest, as it moves four
 *  times a second and few have to know. */
export const readPlayingTime = (): number => time
export const usePlayingTime = (): number => useSyncExternalStore(subscribeClock, () => time)

/** Start the element. `play()` answers with a promise in every browser kilna
 *  runs in, and with nothing in a test's document. */
function start(): void {
  if (media === null) return
  try {
    // Refused or interrupted - a new source loading under it. The state
    // follows the element's own events, so nothing is claimed here.
    Promise.resolve(media.play()).catch(() => undefined)
  } catch {
    // A document with no sound at all.
  }
}

function load(track: Playing): void {
  if (media === null) return
  media.src = fileSrc(track.path)
  start()
}

/** Play a track, from its beginning or from `at`. One loaded already goes on
 *  from where it stands. */
export function playTrack(track: Playing, at?: number): void {
  const now = read()
  if (now.track?.path === track.path && !now.waiting && !now.broken) {
    if (at !== undefined) seekTo(at)
    // The same file by another way in: whose turn it is goes with it.
    if (now.track.turn !== track.turn) change({ track: { ...now.track, turn: track.turn } })
    start()
    return
  }
  media?.pause()
  startAt = at ?? 0
  tick(startAt)
  const waiting = track.away === true
  // Asked for by itself, a clip is to be seen; the queue leaves the window
  // folded if that is how it was left.
  const folded = track.turn !== undefined && now.folded
  change({ track, waiting, playing: false, broken: false, length: 0, folded })
  if (!waiting) load(track)
}

/** The file that was waited for is back in its place. */
export function trackArrived(): void {
  const { track, waiting } = read()
  if (track === null || !waiting) return
  const here = { ...track, away: false }
  change({ track: here, waiting: false })
  load(here)
}

/** Play or pause what is loaded. */
export function togglePlaying(): void {
  const { track, waiting, playing } = read()
  if (track === null || waiting) return
  if (playing) media?.pause()
  else start()
}

export function pausePlaying(): void {
  media?.pause()
}

export function seekTo(at: number): void {
  const { length } = read()
  const to = Math.max(0, length > 0 ? Math.min(at, length) : at)
  if (media !== null) media.currentTime = to
  tick(to)
}

/** Stop, and take the player off the screen. */
export function closePlayer(): void {
  if (media !== null) {
    media.pause()
    media.removeAttribute('src')
    media.load()
  }
  tick(0)
  change({ track: null, playing: false, waiting: false, broken: false, length: 0 })
}

export function setVolume(volume: number, muted = false): void {
  if (media !== null) {
    media.volume = volume
    media.muted = muted
  }
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ volume, muted }))
  } catch {
    // Not stored is not "not applied".
  }
  change({ volume, muted })
}

/**
 * The element the window sounds through: handed over by the shell once it is
 * drawn. The state follows the element's own events and nothing else, so a
 * pause by a headset's button is seen as one made here.
 */
export function soundThrough(element: HTMLMediaElement): () => void {
  media = element
  const { volume, muted, track, waiting } = read()
  element.volume = volume
  element.muted = muted
  const hear: Record<string, () => void> = {
    play: () => {
      quietOthers(element)
      change({ playing: true })
    },
    pause: () => change({ playing: false }),
    ended: () => {
      const { track: over } = read()
      change({ playing: false })
      if (over !== null) enders.forEach((hear_) => hear_(over))
    },
    timeupdate: () => tick(element.currentTime),
    durationchange: () =>
      change({ length: Number.isFinite(element.duration) ? element.duration : 0 }),
    loadedmetadata: () => {
      if (startAt > 0) element.currentTime = startAt
      startAt = 0
    },
    error: () => {
      // Taking the source away is no failure of a file.
      if (element.getAttribute('src') !== null) change({ broken: true, playing: false })
    },
  }
  for (const [name, on] of Object.entries(hear)) element.addEventListener(name, on)
  // A clip with its sound on, started anywhere, is listened to instead.
  const other = (event: Event) => {
    const from = event.target
    if (from instanceof HTMLMediaElement && from !== element && !from.muted) element.pause()
  }
  document.addEventListener('play', other, true)
  if (track !== null && !waiting) load(track)
  return () => {
    for (const [name, on] of Object.entries(hear)) element.removeEventListener(name, on)
    document.removeEventListener('play', other, true)
    element.pause()
    if (media === element) media = null
  }
}

/** Hear of a sound played to its end - not of one stopped or replaced. */
export const whenEnded = (hear: (track: Playing) => void): (() => void) => {
  enders.add(hear)
  return () => {
    enders.delete(hear)
  }
}

/** Two things sounding at once is never what was meant. */
function quietOthers(element: HTMLMediaElement): void {
  for (const one of document.querySelectorAll<HTMLMediaElement>('video, audio')) {
    if (one !== element && !one.muted && !one.paused) one.pause()
  }
}

/** Put a clip's picture away into the bar, or bring it back. */
export const foldClip = (folded: boolean): void => change({ folded })

/** For the tests: as a start of the window finds it. */
export const forgetPlayer = (): void => {
  state = null
  time = 0
  startAt = 0
}

/** Seconds as a clock reads them: `3:07`, or `1:02:45` past the hour. */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds))
  const hours = Math.floor(whole / 3600)
  const minutes = Math.floor((whole % 3600) / 60)
  const rest = String(whole % 60).padStart(2, '0')
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${rest}` : `${minutes}:${rest}`
}
