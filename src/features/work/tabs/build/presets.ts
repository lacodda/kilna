import { useSyncExternalStore } from 'react'
import { timelineOf, TIMELINE_KEY, type Timeline } from '@/features/work/tabs/build/timeline'

/**
 * Timelines of a simple video kept under a name (v1.36): the frame, the fit,
 * the fades and the holds, to start the next video from. What belongs to one
 * track - its trim and its gain - is not in one. On the machine, as the
 * renderer's own settings are.
 */
export interface TimelinePreset {
  name: string
  line: Timeline
}

const STORAGE_KEY = 'kilna.timelinePresets'

/** What a preset holds, every key: one it does not name goes back to the
 *  plugin's settings when it is laid. */
function shapeOf(line: Timeline): Timeline {
  return {
    aspect: line.aspect,
    fit: line.fit,
    lead_in: line.lead_in,
    tail: line.tail,
    video_fade_in: line.video_fade_in,
    video_fade_out: line.video_fade_out,
    audio_fade_in: line.audio_fade_in,
    audio_fade_out: line.audio_fade_out,
  }
}

function stored(): TimelinePreset[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]')
    if (!Array.isArray(kept)) return []
    return kept.flatMap((one: { name?: unknown; line?: unknown } | null) =>
      typeof one?.name === 'string' && one.name !== ''
        ? [{ name: one.name, line: timelineOf({ [TIMELINE_KEY]: one.line as never }) }]
        : [],
    )
  } catch {
    // Storage refused, or not ours to read: none is kept.
    return []
  }
}

let presets: TimelinePreset[] | null = null
const listeners = new Set<() => void>()

const read = (): TimelinePreset[] => (presets ??= stored())

function keep(next: TimelinePreset[]): void {
  presets = next
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
  } catch {
    // Not stored is not "not applied".
  }
  listeners.forEach((hear) => hear())
}

const subscribe = (hear: () => void) => {
  listeners.add(hear)
  return () => {
    listeners.delete(hear)
  }
}

export const useTimelinePresets = (): readonly TimelinePreset[] =>
  useSyncExternalStore(subscribe, read)

/** Keep a timeline under a name; the one that had the name is written over. */
export function keepTimeline(name: string, line: Timeline): void {
  const made = { name, line: shapeOf(line) }
  const now = read()
  keep(
    now.some((one) => one.name === name)
      ? now.map((one) => (one.name === name ? made : one))
      : [...now, made],
  )
}

export const forgetTimeline = (name: string): void => {
  keep(read().filter((one) => one.name !== name))
}

/** The change that lays a preset over a timeline: its trim and gain stay. */
export const laid = (preset: TimelinePreset): Timeline => shapeOf(preset.line)
