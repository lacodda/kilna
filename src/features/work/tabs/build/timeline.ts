import type { JsonValue, Meta } from '@/lib/api/types'

/*
 * A work's simple video as a timeline (v0.149, FR-15): what of the track
 * plays, how loud, how it fades, how long the picture stands before the
 * sound and after it. Kept in the work's fields under `simple_video`, in the
 * shape the simple-video plugin renders by - the plugin's README holds it -
 * and read here the way the plugin reads it, so the preview is the render.
 */

/** The key the timeline is kept under in a work's fields. */
export const TIMELINE_KEY = 'simple_video'

/** The frame's shape (v0.176): wide, tall or square - the plugin's `aspect`. */
export const ASPECTS = ['16:9', '9:16', '1:1'] as const
export type Aspect = (typeof ASPECTS)[number]

/** How the picture takes a frame of another shape (v0.176): fitted whole
 *  over black, fitted whole over its own blur, or cropped to fill it. */
export const FITS = ['black', 'blur', 'crop'] as const
export type Fit = (typeof FITS)[number]

/** A timeline as kept: every value optional, a missing one the settings'. */
export type Timeline = {
  trim_start?: number
  trim_end?: number
  gain_db?: number
  audio_fade_in?: number
  audio_fade_out?: number
  video_fade_in?: number
  video_fade_out?: number
  lead_in?: number
  tail?: number
  aspect?: Aspect
  fit?: Fit
}

/** The timeline's values that are seconds or decibels. */
export type NumberKey = (typeof KEYS)[number]

/** The fades the renderer uses when the timeline names none. */
export type Defaults = { fade_in: number; fade_out: number }

/** How far the gain goes, as the renderer holds it. */
export const GAIN_RANGE = { min: -24, max: 18 } as const

const KEYS = [
  'trim_start',
  'trim_end',
  'gain_db',
  'audio_fade_in',
  'audio_fade_out',
  'video_fade_in',
  'video_fade_out',
  'lead_in',
  'tail',
] as const

const isAspect = (value: unknown): value is Aspect => ASPECTS.includes(value as Aspect)
const isFit = (value: unknown): value is Fit => FITS.includes(value as Fit)

/** The timeline a work's fields keep: each number a number, the shape and
 *  the fit one the plugin frames by, the rest left out. */
export function timelineOf(meta: Meta): Timeline {
  const kept = meta[TIMELINE_KEY]
  if (kept === null || typeof kept !== 'object' || Array.isArray(kept)) return {}
  const out: Timeline = {}
  for (const key of KEYS) {
    const value = kept[key]
    if (typeof value === 'number' && Number.isFinite(value)) out[key] = value
  }
  if (isAspect(kept.aspect)) out.aspect = kept.aspect
  if (isFit(kept.fit)) out.fit = kept.fit
  return out
}

/** A timeline as the fields keep it: only what was set. */
export function storedOf(timeline: Timeline): JsonValue {
  const out: Record<string, JsonValue> = {}
  for (const key of KEYS) {
    const value = timeline[key]
    if (value !== undefined) out[key] = Math.round(value * 1000) / 1000
  }
  if (timeline.aspect !== undefined) out.aspect = timeline.aspect
  if (timeline.fit !== undefined) out.fit = timeline.fit
  return out
}

/** The fades a plugin's settings give, the renderer's own when unset. */
export function defaultsOf(settings: Readonly<Record<string, JsonValue>>): Defaults {
  const number = (key: string, or: number) => {
    const value = settings[key]
    return typeof value === 'number' && value >= 0 ? value : or
  }
  return { fade_in: number('fade_in', 0), fade_out: number('fade_out', 6) }
}

/** What a render does, every value settled - as the plugin's `Plan`. */
export type Plan = {
  trimStart: number
  /** Seconds of the track that play. */
  sound: number
  gainDb: number
  audioFadeIn: number
  audioFadeOut: number
  videoFadeIn: number
  videoFadeOut: number
  leadIn: number
  tail: number
  /** The whole video: the picture before the sound, the sound, after it. */
  total: number
  aspect: Aspect
  fit: Fit
}

/** The plan a render of a track `length` seconds long follows. */
export function planOf(timeline: Timeline, length: number, defaults: Defaults): Plan {
  const atLeastZero = (value: number | undefined, or: number) => Math.max(0, value ?? or)
  const trimStart = Math.min(atLeastZero(timeline.trim_start, 0), length)
  const end =
    timeline.trim_end !== undefined && timeline.trim_end > trimStart
      ? Math.min(timeline.trim_end, length)
      : length
  const sound = Math.max(0, end - trimStart)
  const fit = (seconds: number) => Math.min(seconds, sound)
  const leadIn = atLeastZero(timeline.lead_in, 0)
  const tail = atLeastZero(timeline.tail, 0)
  return {
    trimStart,
    sound,
    gainDb: Math.min(GAIN_RANGE.max, Math.max(GAIN_RANGE.min, timeline.gain_db ?? 0)),
    audioFadeIn: fit(atLeastZero(timeline.audio_fade_in, defaults.fade_in)),
    audioFadeOut: fit(atLeastZero(timeline.audio_fade_out, defaults.fade_out)),
    videoFadeIn: atLeastZero(timeline.video_fade_in, defaults.fade_in),
    videoFadeOut: atLeastZero(timeline.video_fade_out, defaults.fade_out),
    leadIn,
    tail,
    total: leadIn + sound + tail,
    aspect: timeline.aspect ?? '16:9',
    fit: timeline.fit ?? 'black',
  }
}

/** A frame of `aspect` whose short side is `short`, width by height - as
 *  the plugin makes it at its preset's short side. */
export function frameOf(aspect: Aspect, short: number): { width: number; height: number } {
  const long = Math.round((short * 16) / 9)
  if (aspect === '9:16') return { width: short, height: long }
  if (aspect === '1:1') return { width: short, height: short }
  return { width: long, height: short }
}

/** The share of the frame's short side the blur behind a fitted picture
 *  spreads over - the plugin's own, so the preview blurs as the render. */
export const BLUR_SHARE = 27

/** Where a picture of `natural` size is drawn in a frame of `frame` size. */
export type Placement = { x: number; y: number; w: number; h: number }

/** A picture placed in a frame: fitted whole, centred, or covering it whole,
 *  centred, what stands outside to be cut. */
export function placeIn(
  natural: { w: number; h: number },
  frame: { width: number; height: number },
  cover: boolean,
): Placement {
  const scales = [frame.width / natural.w, frame.height / natural.h]
  const scale = cover ? Math.max(...scales) : Math.min(...scales)
  const w = natural.w * scale
  const h = natural.h * scale
  return { x: (frame.width - w) / 2, y: (frame.height - h) / 2, w, h }
}

/** How bright the picture is at second `t` of the video, from 0 to 1. */
export function pictureAt(plan: Plan, t: number): number {
  if (t < 0 || t > plan.total) return 0
  const fadeIn = plan.videoFadeIn > 0 ? Math.min(1, t / plan.videoFadeIn) : 1
  const toEnd = plan.total - t
  const fadeOut = plan.videoFadeOut > 0 ? Math.min(1, toEnd / plan.videoFadeOut) : 1
  return Math.max(0, Math.min(fadeIn, fadeOut))
}

/** How loud the sound is at second `t` of the video, as a factor: the gain
 *  and the fades, silence before the sound and after it. */
export function soundAt(plan: Plan, t: number): number {
  const into = t - plan.leadIn
  if (into < 0 || into > plan.sound) return 0
  const gain = 10 ** (plan.gainDb / 20)
  const fadeIn = plan.audioFadeIn > 0 ? Math.min(1, into / plan.audioFadeIn) : 1
  const left = plan.sound - into
  const fadeOut = plan.audioFadeOut > 0 ? Math.min(1, left / plan.audioFadeOut) : 1
  return gain * Math.max(0, Math.min(fadeIn, fadeOut))
}

/** The loudest a channel gets, `count` buckets across: what a waveform is
 *  drawn from. */
export function peaksOf(channels: readonly Float32Array[], count: number): number[] {
  const length = channels[0]?.length ?? 0
  if (length === 0 || count <= 0) return []
  const size = Math.max(1, Math.floor(length / count))
  const out: number[] = []
  for (let bucket = 0; bucket < count; bucket++) {
    const from = bucket * size
    if (from >= length) break
    const to = Math.min(length, from + size)
    let peak = 0
    for (const channel of channels) {
      for (let at = from; at < to; at++) {
        const value = Math.abs(channel[at] ?? 0)
        if (value > peak) peak = value
      }
    }
    out.push(peak)
  }
  return out
}

/** Whether the track clips once the gain is put on: its loudest sample over
 *  full scale. */
export function clips(peak: number, gainDb: number): boolean {
  return peak * 10 ** (gainDb / 20) > 1
}
