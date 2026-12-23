import { useEffect, useId, useRef, useState, type PointerEvent, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Gauge, Minus, Pause, Play, Plus } from 'lucide-react'
import { fileSrc } from '@/lib/api/assets'
import { formatDelta } from '@/lib/format'
import { formatSeconds } from '@/lib/timecode'
import { Button } from '@/components/ui/button'
import { NumberField } from '@/components/ui/number-field'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Slider } from '@/components/ui/slider'
import {
  ASPECTS,
  BLUR_SHARE,
  clips,
  FITS,
  frameOf,
  GAIN_RANGE,
  pictureAt,
  placeIn,
  planOf,
  soundAt,
  type Aspect,
  type Defaults,
  type Fit,
  type NumberKey,
  type Plan,
  type Timeline,
} from '@/features/work/tabs/build/timeline'
import { FadeHandles } from '@/features/work/tabs/build/FadeHandles'
import { PresetMenu } from '@/features/work/tabs/build/PresetMenu'
import { useDecoded, type Decoded } from '@/features/work/tabs/build/useBuild'

/** What a simple video is built from, as the editor draws it. */
export interface EditorSources {
  /** The picture, whole: a still or a loop. */
  picture: string | null
  looped: boolean
  /** What the picture is called on screen; the kind of picture it is
   *  where none is given. */
  pictureName?: string | null
  /** The track, whole. */
  track: string | null
  /** What the track is called on screen. */
  trackName: string | null
}

interface Props {
  sources: EditorSources
  /** The timeline being set. */
  line: Timeline
  /** The fades the plugin's settings give where the timeline names none. */
  defaults: Defaults
  /** A change to the timeline; a key set to `undefined` goes back to the
   *  settings. */
  onChange: (patch: Timeline) => void
  /** Said in a track's head when it has nothing yet. */
  noPicture: string
  noTrack: string
  /** What stands in a track's head beside what it holds: the Tools
   *  screen's pickers. */
  pictureAction?: ReactNode
  trackAction?: ReactNode
  /** A measure of the track is running, or another run is. */
  busy: boolean
  /** Measure the track, for the gain that brings it to the loudness set. */
  onMeasure: () => void
}

/**
 * A simple video's two tracks (v0.149, FR-15): V1, the picture - its frame,
 * how it takes it, the picture held before the sound and after it, its fades
 * from black and to black on the bar - and A1, the sound - its waveform with
 * the trim and the fades on it, and its gain - over a live preview of all of
 * it before anything is rendered.
 *
 * The Build tab edits a work's own timeline with it, and the Tools screen a
 * timeline for files from disk (v0.176): the editor keeps nothing itself.
 * The preview follows the plan the plugin renders by (`planOf`), so it is
 * what the render makes.
 */
export function VideoEditor({
  sources,
  line,
  defaults,
  onChange,
  noPicture,
  noTrack,
  pictureAction,
  trackAction,
  busy,
  onMeasure,
}: Props) {
  const { t } = useTranslation()
  const decoded = useDecoded(sources.track)
  const length = ('length' in decoded ? decoded.length : null) ?? line.trim_end ?? 0
  const plan = planOf(line, length, defaults)
  const clipping = decoded.state === 'ready' && clips(decoded.peak, plan.gainDb)

  // What applies when a box is empty: the plan's value.
  const effective: Record<NumberKey, number> = {
    trim_start: plan.trimStart,
    trim_end: plan.trimStart + plan.sound,
    gain_db: plan.gainDb,
    audio_fade_in: plan.audioFadeIn,
    audio_fade_out: plan.audioFadeOut,
    video_fade_in: plan.videoFadeIn,
    video_fade_out: plan.videoFadeOut,
    lead_in: plan.leadIn,
    tail: plan.tail,
  }
  const seconds = (key: NumberKey, label: string, max?: number) => (
    <label className="flex flex-col gap-1 text-xs text-dim">
      {label}
      <NumberField
        aria-label={label}
        value={line[key] ?? null}
        placeholder={formatSeconds(effective[key])}
        min={0}
        max={max}
        step={0.1}
        unit={t('build.seconds')}
        className="w-28"
        onValueChange={(value) => onChange({ [key]: value ?? undefined })}
      />
    </label>
  )

  return (
    <>
      <Preview plan={plan} picture={sources.picture} looped={sources.looped} decoded={decoded} />

      <section
        aria-label={t('build.v1')}
        className="flex flex-col gap-2 rounded-lg border border-line p-3"
      >
        <header className="flex flex-wrap items-center gap-2">
          <b className="text-sm font-semibold">{t('build.v1')}</b>
          <span className="min-w-0 truncate text-xs text-dim">
            {sources.picture === null
              ? noPicture
              : (sources.pictureName ?? (sources.looped ? t('build.loop') : t('build.still')))}
          </span>
          {pictureAction}
          <span className="ml-auto flex items-center gap-2">
            <PresetMenu line={line} onChange={onChange} />
            <span className="font-mono text-xs text-dim">{formatSeconds(plan.total)}</span>
          </span>
        </header>
        <VideoBar plan={plan} onChange={onChange} />
        <div className="flex flex-wrap items-end gap-3">
          {seconds('lead_in', t('build.leadIn'))}
          {seconds('tail', t('build.tail'))}
        </div>
        {/* A row of its own: a segment is shorter than a number box, and
            beside them its caption stood lower than theirs. */}
        <div className="flex flex-wrap items-end gap-3">
          <Framing aspect={plan.aspect} fit={plan.fit} onChange={onChange} />
        </div>
      </section>

      <section
        aria-label={t('build.a1')}
        className="flex flex-col gap-2 rounded-lg border border-line p-3"
      >
        <header className="flex flex-wrap items-center gap-2">
          <b className="text-sm font-semibold">{t('build.a1')}</b>
          <span className="min-w-0 truncate text-xs text-dim">
            {sources.track === null ? noTrack : (sources.trackName ?? sources.track)}
          </span>
          {trackAction}
          <span className="ml-auto font-mono text-xs text-dim">{formatSeconds(plan.sound)}</span>
        </header>
        <Waveform decoded={decoded} plan={plan} onChange={onChange} empty={noTrack} />
        <div className="flex flex-wrap items-end gap-3">
          {seconds('trim_start', t('build.trimStart'), length || undefined)}
          {seconds('trim_end', t('build.trimEnd'), length || undefined)}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-xs text-dim">{t('build.gain')}</span>
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={t('build.quieter')}
            onClick={() => onChange({ gain_db: Math.max(GAIN_RANGE.min, plan.gainDb - 1) })}
          >
            <Minus aria-hidden />
          </Button>
          <Slider
            aria-label={t('build.gain')}
            className="w-48"
            min={GAIN_RANGE.min}
            max={GAIN_RANGE.max}
            step={0.5}
            value={plan.gainDb}
            onValueChange={(value) =>
              onChange({ gain_db: typeof value === 'number' ? value : (value[0] ?? 0) })
            }
          />
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={t('build.louder')}
            onClick={() => onChange({ gain_db: Math.min(GAIN_RANGE.max, plan.gainDb + 1) })}
          >
            <Plus aria-hidden />
          </Button>
          <span className={clipping ? 'font-mono text-xs text-bad' : 'font-mono text-xs text-dim'}>
            {t('build.gainValue', { db: formatDelta(plan.gainDb, 1) })}
          </span>
          {clipping && <span className="text-xs text-bad">{t('build.clips')}</span>}
          <Button
            size="sm"
            variant="ghost"
            disabled={busy || sources.track === null}
            onClick={onMeasure}
          >
            <Gauge aria-hidden />
            {t('build.optimal')}
          </Button>
        </div>
      </section>
    </>
  )
}

/** The frame's shape and how the picture takes it (v0.176). */
function Framing({
  aspect,
  fit,
  onChange,
}: {
  aspect: Aspect
  fit: Fit
  onChange: (patch: Timeline) => void
}) {
  const { t } = useTranslation()
  const id = useId()
  return (
    <>
      <div className="flex flex-col gap-1 text-xs text-dim">
        <span id={`${id}-aspect`}>{t('build.aspect')}</span>
        <SegmentedControl
          aria-labelledby={`${id}-aspect`}
          value={aspect}
          onValueChange={(next) => onChange({ aspect: next as Aspect })}
        >
          {ASPECTS.map((one) => (
            <Segment key={one} value={one}>
              {one}
            </Segment>
          ))}
        </SegmentedControl>
      </div>
      <div className="flex flex-col gap-1 text-xs text-dim">
        <span id={`${id}-fit`}>{t('build.fit')}</span>
        <SegmentedControl
          aria-labelledby={`${id}-fit`}
          value={fit}
          onValueChange={(next) => onChange({ fit: next as Fit })}
        >
          {FITS.map((one) => (
            <Segment key={one} value={one}>
              {t(`build.fits.${one}`)}
            </Segment>
          ))}
        </SegmentedControl>
      </div>
    </>
  )
}

/** The picture's track: the hold before the sound, the sound, the hold
 *  after, and the fades from black and to black on it, by their handles. */
function VideoBar({ plan, onChange }: { plan: Plan; onChange: (patch: Timeline) => void }) {
  const { t } = useTranslation()
  const share = (seconds: number) =>
    plan.total > 0 ? `${String((seconds / plan.total) * 100)}%` : '0%'
  return (
    <div className="relative h-12 w-full">
      <div
        className="flex h-12 w-full overflow-hidden rounded-md bg-soft"
        role="img"
        aria-label={t('build.v1Bar', {
          lead: formatSeconds(plan.leadIn),
          sound: formatSeconds(plan.sound),
          tail: formatSeconds(plan.tail),
        })}
      >
        <span className="h-full bg-line" style={{ width: share(plan.leadIn) }} />
        <span className="h-full bg-accent-soft" style={{ width: share(plan.sound) }} />
        <span className="h-full bg-line" style={{ width: share(plan.tail) }} />
      </div>
      <FadeHandles
        span={plan.total}
        from={0}
        to={plan.total}
        fadeIn={plan.videoFadeIn}
        fadeOut={plan.videoFadeOut}
        max={plan.total}
        labels={{ in: t('build.videoFadeIn'), out: t('build.videoFadeOut') }}
        onFade={(end, seconds) =>
          onChange(end === 'in' ? { video_fade_in: seconds } : { video_fade_out: seconds })
        }
      />
    </div>
  )
}

const WAVE_HEIGHT = 72
/** How near an edge of the trim a press takes that edge, in pixels. */
const GRAB = 8

/** The track's waveform, what plays lit and the rest dimmed, with the edges
 *  of the trim dragged by the pointer and the fades by their handles. */
function Waveform({
  decoded,
  plan,
  onChange,
  empty,
}: {
  decoded: Decoded
  plan: Plan
  onChange: (patch: Timeline) => void
  /** Said where there is no track to draw. */
  empty: string
}) {
  const { t } = useTranslation()
  const canvas = useRef<HTMLCanvasElement>(null)
  const dragging = useRef<'start' | 'end' | null>(null)
  const ready = decoded.state === 'ready' ? decoded : null

  useEffect(() => {
    const element = canvas.current
    const context = element?.getContext('2d')
    if (element === null || context === null || context === undefined || ready === null) return
    const width = element.clientWidth
    element.width = width
    element.height = WAVE_HEIGHT
    const styles = getComputedStyle(element)
    const lit = styles.getPropertyValue('--color-accent').trim() || 'currentColor'
    const dim = styles.getPropertyValue('--color-line-2').trim() || 'gray'
    const from = (plan.trimStart / ready.length) * width
    const to = ((plan.trimStart + plan.sound) / ready.length) * width
    context.clearRect(0, 0, width, WAVE_HEIGHT)
    const bar = width / ready.peaks.length
    ready.peaks.forEach((peak, at) => {
      const x = at * bar
      const h = Math.max(1, peak * (WAVE_HEIGHT - 4))
      context.fillStyle = x >= from && x <= to ? lit : dim
      context.fillRect(x, (WAVE_HEIGHT - h) / 2, Math.max(1, bar - 0.5), h)
    })
    context.fillStyle = lit
    context.fillRect(from - 1, 0, 2, WAVE_HEIGHT)
    context.fillRect(to - 1, 0, 2, WAVE_HEIGHT)
  }, [ready, plan.trimStart, plan.sound])

  if (decoded.state !== 'ready') {
    return (
      <p className="flex h-18 items-center text-xs text-faint">
        {decoded.state === 'loading'
          ? t('build.decoding')
          : decoded.state === 'unsupported'
            ? t('build.noWaveform')
            : decoded.state === 'failed'
              ? t('build.cannotDecode')
              : empty}
      </p>
    )
  }

  const secondAt = (event: PointerEvent<HTMLCanvasElement>) => {
    const box = event.currentTarget.getBoundingClientRect()
    const share = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width))
    return Math.round(share * decoded.length * 10) / 10
  }
  const edgeAt = (event: PointerEvent<HTMLCanvasElement>) => {
    const box = event.currentTarget.getBoundingClientRect()
    const x = event.clientX - box.left
    const from = (plan.trimStart / decoded.length) * box.width
    const to = ((plan.trimStart + plan.sound) / decoded.length) * box.width
    if (Math.abs(x - from) <= GRAB) return 'start'
    if (Math.abs(x - to) <= GRAB) return 'end'
    return null
  }

  return (
    <div className="relative h-18 w-full">
      <canvas
        ref={canvas}
        role="img"
        aria-label={t('build.waveform', {
          from: formatSeconds(plan.trimStart),
          to: formatSeconds(plan.trimStart + plan.sound),
        })}
        className="h-18 w-full cursor-ew-resize rounded-md bg-soft"
        onPointerDown={(event) => {
          dragging.current = edgeAt(event)
          if (dragging.current !== null) event.currentTarget.setPointerCapture(event.pointerId)
        }}
        onPointerMove={(event) => {
          if (dragging.current === null) return
          const at = secondAt(event)
          if (dragging.current === 'start') {
            onChange({ trim_start: Math.min(at, plan.trimStart + plan.sound - 0.5) })
          } else {
            onChange({ trim_end: Math.max(at, plan.trimStart + 0.5) })
          }
        }}
        onPointerUp={() => {
          dragging.current = null
        }}
      />
      <FadeHandles
        span={decoded.length}
        from={plan.trimStart}
        to={plan.trimStart + plan.sound}
        fadeIn={plan.audioFadeIn}
        fadeOut={plan.audioFadeOut}
        max={plan.sound}
        labels={{ in: t('build.audioFadeIn'), out: t('build.audioFadeOut') }}
        onFade={(end, seconds) =>
          onChange(end === 'in' ? { audio_fade_in: seconds } : { audio_fade_out: seconds })
        }
      />
    </div>
  )
}

/** The size the preview is drawn at: its frame's short side, in pixels. */
const PREVIEW_SHORT = 360

/** The video before it is rendered: the picture in its frame with its fades
 *  on a canvas, the sound with its trim, gain and fades through Web Audio,
 *  played and stopped by the button or the space bar. */
function Preview({
  plan,
  picture,
  looped,
  decoded,
}: {
  plan: Plan
  picture: string | null
  looped: boolean
  decoded: Decoded
}) {
  const { t } = useTranslation()
  const canvas = useRef<HTMLCanvasElement>(null)
  const still = useRef<HTMLImageElement>(null)
  const loop = useRef<HTMLVideoElement>(null)
  const [at, setAt] = useState(0)
  const [playing, setPlaying] = useState(false)
  const audio = useRef<{
    context: AudioContext
    source: AudioBufferSourceNode
    gain: GainNode
  } | null>(null)
  const started = useRef({ wall: 0, from: 0 })
  const frame = frameOf(plan.aspect, PREVIEW_SHORT)

  // One frame drawn as the render frames it: the picture over black, over
  // its own blur, or cropped to fill - and the whole frame as bright as the
  // fades make it at this second, as the render fades the whole frame.
  const draw = (second: number) => {
    const context = canvas.current?.getContext('2d')
    if (context === null || context === undefined) return
    const { width, height } = context.canvas
    // The frame's ground is the black the render pads with, by its token.
    const black = getComputedStyle(context.canvas).getPropertyValue('--color-black').trim()
    context.globalAlpha = 1
    context.filter = 'none'
    if (black !== '') context.fillStyle = black
    context.fillRect(0, 0, width, height)
    const source = looped ? loop.current : still.current
    const natural =
      source instanceof HTMLVideoElement
        ? { w: source.videoWidth, h: source.videoHeight }
        : source instanceof HTMLImageElement
          ? { w: source.naturalWidth, h: source.naturalHeight }
          : { w: 0, h: 0 }
    if (source === null || natural.w === 0) return
    const box = { width, height }
    if (plan.fit === 'blur') {
      // Spread past the frame by the blur's reach, so its edges are the
      // picture's colour rather than the blur fading into nothing.
      const reach = Math.min(width, height) / BLUR_SHARE
      const back = placeIn(natural, box, true)
      context.filter = `blur(${String(reach)}px)`
      context.drawImage(
        source,
        back.x - reach * 2,
        back.y - reach * 2,
        back.w + reach * 4,
        back.h + reach * 4,
      )
      context.filter = 'none'
    }
    const front = placeIn(natural, box, plan.fit === 'crop')
    context.drawImage(source, front.x, front.y, front.w, front.h)
    const dark = 1 - pictureAt(plan, second)
    if (dark > 0) {
      context.globalAlpha = dark
      context.fillRect(0, 0, width, height)
      context.globalAlpha = 1
    }
  }

  const stop = () => {
    audio.current?.source.stop()
    void audio.current?.context.close()
    audio.current = null
    loop.current?.pause()
    setPlaying(false)
  }

  const play = () => {
    const from = at >= plan.total ? 0 : at
    started.current = { wall: performance.now(), from }
    if (decoded.state === 'ready' && typeof AudioContext !== 'undefined') {
      const context = new AudioContext()
      const source = context.createBufferSource()
      source.buffer = decoded.buffer
      const gain = context.createGain()
      gain.gain.value = soundAt(plan, from)
      source.connect(gain).connect(context.destination)
      const into = from - plan.leadIn
      if (into < plan.sound) {
        const wait = Math.max(0, -into)
        const offset = plan.trimStart + Math.max(0, into)
        source.start(context.currentTime + wait, offset, plan.sound - Math.max(0, into))
      }
      audio.current = { context, source, gain }
    }
    void loop.current?.play()
    setAt(from)
    setPlaying(true)
  }

  // While it plays, the clock is the wall's: the frame and the sound's level
  // follow it, and it stops at the end. Stopped, the frame is drawn again
  // whenever what it shows changes - the shape, the fit, a fade.
  useEffect(() => {
    if (!playing) {
      draw(at)
      return
    }
    let tick = 0
    const step = () => {
      const second = started.current.from + (performance.now() - started.current.wall) / 1000
      if (second >= plan.total) {
        setAt(plan.total)
        stop()
        return
      }
      if (audio.current !== null) audio.current.gain.gain.value = soundAt(plan, second)
      draw(second)
      setAt(second)
      tick = requestAnimationFrame(step)
    }
    tick = requestAnimationFrame(step)
    return () => cancelAnimationFrame(tick)
    // `draw` and `stop` read the latest plan through the closure each frame.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, plan.total, plan.aspect, plan.fit, plan.videoFadeIn, plan.videoFadeOut])

  useEffect(() => () => stop(), [])

  // The space bar plays and stops, unless a box is being typed in or a
  // handle is being moved.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null
      if (
        event.code !== 'Space' ||
        target?.closest('input, textarea, [contenteditable], [role="slider"], button')
      )
        return
      event.preventDefault()
      if (playing) stop()
      else play()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  return (
    <section aria-label={t('build.preview')} className="flex flex-col gap-2">
      <div className="flex max-w-xl justify-center">
        <canvas
          ref={canvas}
          width={frame.width}
          height={frame.height}
          className={plan.aspect === '16:9' ? 'h-auto w-full rounded-lg' : 'h-90 w-auto rounded-lg'}
          style={{ aspectRatio: `${String(frame.width)} / ${String(frame.height)}` }}
          role="img"
          aria-label={t('build.preview')}
        />
      </div>
      {picture !== null &&
        (looped ? (
          <video
            ref={loop}
            src={fileSrc(picture)}
            muted
            loop
            playsInline
            className="hidden"
            onLoadedData={() => draw(at)}
          />
        ) : (
          <img
            ref={still}
            src={fileSrc(picture)}
            alt=""
            className="hidden"
            onLoad={() => draw(at)}
          />
        ))}
      <div className="flex max-w-xl items-center gap-2">
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={playing ? t('build.pause') : t('build.play')}
          disabled={plan.total <= 0}
          onClick={() => (playing ? stop() : play())}
        >
          {playing ? <Pause aria-hidden /> : <Play aria-hidden />}
        </Button>
        <Slider
          aria-label={t('build.scrub')}
          className="flex-1"
          min={0}
          max={Math.max(plan.total, 0.1)}
          step={0.1}
          value={Math.min(at, plan.total)}
          onValueChange={(value) => {
            if (playing) stop()
            const second = typeof value === 'number' ? value : (value[0] ?? 0)
            setAt(second)
            draw(second)
          }}
        />
        <span className="font-mono text-xs text-dim">
          {formatSeconds(at)} / {formatSeconds(plan.total)}
        </span>
      </div>
    </section>
  )
}
