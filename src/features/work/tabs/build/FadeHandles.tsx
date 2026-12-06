import { useRef, type KeyboardEvent, type PointerEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { formatNumber } from '@/lib/format'
import { cn } from '@/lib/utils'

/** Which end of a track a fade stands at. */
export type FadeEnd = 'in' | 'out'

/** How far one press of an arrow moves a fade, and with Shift held. */
const STEP = 0.1
const BIG_STEP = 1

interface Props {
  /** How many seconds the track's width stands for. */
  span: number
  /** Where the stretch that fades begins and ends, in the track's seconds:
   *  the whole video on V1, what of the sound plays on A1. */
  from: number
  to: number
  fadeIn: number
  fadeOut: number
  /** The longest a fade may be. */
  max: number
  /** What each handle is called, for a reader who cannot see it. */
  labels: Record<FadeEnd, string>
  /** A fade set, or `undefined` to give it back to the settings. */
  onFade: (end: FadeEnd, seconds: number | undefined) => void
}

/**
 * The fades of a track drawn on it (v0.176, FR-15 15.2): the stretch that
 * fades in shaded from the top-left corner of what plays, the one that fades
 * out to its top-right corner, and a handle on the top edge where each fade
 * ends. A handle is dragged along the track, or moved by the arrows as the
 * slider it is - a tenth of a second a press, a second with Shift, Home and
 * End to none and the longest - and a double click or Delete gives the fade
 * back to the plugin's settings.
 *
 * Laid over its track, which must be `relative`: the track draws itself and
 * this draws only the fades.
 */
export function FadeHandles({ span, from, to, fadeIn, fadeOut, max, labels, onFade }: Props) {
  const box = useRef<HTMLDivElement>(null)
  const dragging = useRef<FadeEnd | null>(null)
  if (span <= 0 || to <= from) return null

  const share = (seconds: number) => `${String((seconds / span) * 100)}%`
  const settle = (seconds: number) => Math.round(Math.min(max, Math.max(0, seconds)) * 10) / 10

  /** The fade a pointer at this x sets, for the handle being dragged. */
  const fadeAt = (event: PointerEvent<HTMLElement>, end: FadeEnd) => {
    const rect = box.current?.getBoundingClientRect()
    if (rect === undefined || rect.width === 0) return null
    const at = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width)) * span
    return settle(end === 'in' ? at - from : to - at)
  }

  const handle = (end: FadeEnd) => {
    const seconds = end === 'in' ? fadeIn : fadeOut
    const at = end === 'in' ? from + seconds : to - seconds
    const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
      const step = event.shiftKey ? BIG_STEP : STEP
      // A fade grows towards the middle of the track: the right arrow
      // lengthens a fade in and shortens a fade out, as a drag would.
      const toward = end === 'in' ? 1 : -1
      const next: Record<string, number | undefined> = {
        ArrowRight: settle(seconds + step * toward),
        ArrowUp: settle(seconds + step),
        ArrowLeft: settle(seconds - step * toward),
        ArrowDown: settle(seconds - step),
        Home: 0,
        End: max,
      }
      if (event.key === 'Delete' || event.key === 'Backspace') {
        event.preventDefault()
        onFade(end, undefined)
        return
      }
      if (!(event.key in next)) return
      event.preventDefault()
      onFade(end, next[event.key])
    }
    return (
      <Handle
        key={end}
        end={end}
        left={share(at)}
        seconds={seconds}
        max={max}
        label={labels[end]}
        onKeyDown={onKeyDown}
        onPointerDown={(event) => {
          event.stopPropagation()
          dragging.current = end
          event.currentTarget.setPointerCapture(event.pointerId)
        }}
        onPointerMove={(event) => {
          if (dragging.current !== end) return
          const next = fadeAt(event, end)
          if (next !== null) onFade(end, next)
        }}
        onPointerUp={() => {
          dragging.current = null
        }}
        onDoubleClick={() => onFade(end, undefined)}
      />
    )
  }

  return (
    <div ref={box} className="pointer-events-none absolute inset-0">
      {/* The faded stretches, shaded: what stands above the line from the
          corner to the handle is what the fade takes away. */}
      <svg
        aria-hidden
        className="absolute inset-0 size-full"
        viewBox={`0 0 ${String(span)} 1`}
        preserveAspectRatio="none"
      >
        {fadeIn > 0 && (
          <polygon
            className="fill-black/40"
            points={`${String(from)},0 ${String(from)},1 ${String(from + fadeIn)},0`}
          />
        )}
        {fadeOut > 0 && (
          <polygon
            className="fill-black/40"
            points={`${String(to - fadeOut)},0 ${String(to)},0 ${String(to)},1`}
          />
        )}
        <polyline
          className="fill-none stroke-accent"
          vectorEffect="non-scaling-stroke"
          strokeWidth={1.5}
          points={`${String(from)},1 ${String(from + fadeIn)},0 ${String(to - fadeOut)},0 ${String(to)},1`}
        />
      </svg>
      {handle('in')}
      {handle('out')}
    </div>
  )
}

/** One handle: a knob on the track's top edge, a slider to the keyboard. */
function Handle({
  end,
  left,
  seconds,
  max,
  label,
  onKeyDown,
  onPointerDown,
  onPointerMove,
  onPointerUp,
  onDoubleClick,
}: {
  end: FadeEnd
  left: string
  seconds: number
  max: number
  label: string
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void
  onPointerDown: (event: PointerEvent<HTMLElement>) => void
  onPointerMove: (event: PointerEvent<HTMLElement>) => void
  onPointerUp: () => void
  onDoubleClick: () => void
}) {
  const { t } = useTranslation()
  const said = t('build.fadeValue', { seconds: formatNumber(seconds, 1) })
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={Math.round(max * 10) / 10}
      aria-valuenow={seconds}
      aria-valuetext={said}
      title={`${label}: ${said}`}
      data-fade={end}
      className="group pointer-events-auto absolute top-0 flex w-4 -translate-x-1/2 cursor-ew-resize touch-none justify-center outline-none select-none"
      style={{ left }}
      onKeyDown={onKeyDown}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onDoubleClick={onDoubleClick}
    >
      <span className="size-3 rounded-sm border border-bg bg-accent shadow-sm group-focus-visible:ring-2 group-focus-visible:ring-accent" />
      {/* The length reads towards the middle of the track, from the knob's
          centre: a fade at the very start or end stays inside the track. */}
      <span
        className={cn(
          'absolute top-3.5 rounded-sm bg-bg/80 px-1 font-mono text-xs leading-tight whitespace-nowrap text-dim',
          end === 'in' ? 'left-1/2' : 'right-1/2',
        )}
      >
        {said}
      </span>
    </div>
  )
}
