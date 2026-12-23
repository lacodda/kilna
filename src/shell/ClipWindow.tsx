import { useEffect, useState, type KeyboardEvent, type PointerEvent, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { Maximize, Minus, Move, MoveDiagonal2, X } from 'lucide-react'
import { closePlayer, foldClip, togglePlaying, usePlaying } from '@/lib/player'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'

/** Where the window stands, from the top left, and its longer side. */
interface Placed {
  x: number
  y: number
  size: number
}

const STORAGE_KEY = 'kilna.clipWindow'
const SIZE = { usual: 420, least: 220, most: 1600 }
/** What an arrow moves by. */
const STEP = 24
/** The player bar and a margin: the window never lies under it. */
const BELOW = 76
/** Its own head, over the picture. */
const HEAD = 32

const within = (value: number, least: number, most: number): number =>
  Math.min(most, Math.max(least, value))

/** Kept in sight in whatever window it is drawn in now. */
const held = ({ x, y, size }: Placed): Placed => ({
  x: within(x, 0, Math.max(0, window.innerWidth - 120)),
  y: within(y, 0, Math.max(0, window.innerHeight - BELOW - HEAD)),
  size: within(size, SIZE.least, SIZE.most),
})

function stored(): Placed {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (typeof kept === 'object' && kept !== null) {
      const { x, y, size } = kept as Record<string, unknown>
      if ([x, y, size].every((one) => typeof one === 'number' && Number.isFinite(one))) {
        return held({ x, y, size } as Placed)
      }
    }
  } catch {
    // Storage refused, or not ours to read: where it stands at first.
  }
  const size = SIZE.usual
  return held({
    x: window.innerWidth - size - 24,
    y: window.innerHeight - BELOW - HEAD - (size * 9) / 16 - 16,
    size,
  })
}

/**
 * The picture of a clip that plays, over whatever screen is open (v1.35,
 * ADR 0190). It is the player's own element: folded into the bar, or with a
 * sound on, the element stays where it is and is not drawn, so a clip goes on
 * to be heard without a break.
 */
export function ClipWindow({ element }: { element: RefObject<HTMLVideoElement | null> }) {
  const { t } = useTranslation()
  const { track, folded } = usePlaying()
  const [placed, setPlaced] = useState(stored)
  const [ratio, setRatio] = useState(16 / 9)
  const shown = track?.clip === true && !folded

  const keep = (next: Placed) => {
    const settled = held(next)
    setPlaced(settled)
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(settled))
    } catch {
      // Not stored is not "not applied".
    }
  }
  const moving = useDrag(placed, setPlaced, keep, (from, dx, dy) => ({
    ...from,
    x: from.x + dx,
    y: from.y + dy,
  }))
  // Dragged by its corner along the side that is the longer one.
  const sizing = useDrag(placed, setPlaced, keep, (from, dx, dy) => ({
    ...from,
    size: from.size + (ratio >= 1 ? dx : dy),
  }))

  // Alone on the screen it has none of kilna's controls beside it.
  useEffect(() => {
    const change = () => {
      const video = element.current
      if (video !== null) video.controls = document.fullscreenElement === video
    }
    document.addEventListener('fullscreenchange', change)
    return () => document.removeEventListener('fullscreenchange', change)
  }, [element])
  const fill = () => {
    element.current?.requestFullscreen().catch(() => undefined)
  }

  const wide = ratio >= 1 ? placed.size : placed.size * ratio
  // Never taller than the room above the bar, whatever its shape.
  const width = `min(${wide}px, 100vw - 16px, (100vh - ${BELOW + HEAD}px) * ${ratio})`

  return (
    <section
      hidden={!shown}
      aria-label={t('clip.title')}
      style={{
        width,
        left: `min(${placed.x}px, 100vw - ${width})`,
        top: `min(${placed.y}px, 100vh - ${BELOW + HEAD}px - ${width} / ${ratio})`,
      }}
      className="group/clip fixed z-30 flex flex-col overflow-hidden ring-in rounded-lg border border-line bg-raise shadow-lg [&[hidden]]:hidden"
    >
      <div
        {...moving.pointer}
        className="flex h-8 shrink-0 cursor-grab touch-none items-center gap-1 pr-1 pl-2 select-none active:cursor-grabbing"
      >
        <span className="min-w-0 flex-1 truncate text-xs text-dim" title={track?.name}>
          {track?.about.title}
        </span>
        <HeadButton label={t('clip.move')} onKeyDown={moving.keys} icon={<Move aria-hidden />} />
        <HeadButton label={t('clip.full')} onClick={fill} icon={<Maximize aria-hidden />} />
        <HeadButton
          label={t('clip.fold')}
          onClick={() => foldClip(true)}
          icon={<Minus aria-hidden />}
        />
        <HeadButton label={t('player.close')} onClick={closePlayer} icon={<X aria-hidden />} />
      </div>
      <video
        ref={element}
        data-player
        preload="auto"
        playsInline
        aria-label={track?.name}
        className="block w-full bg-bg"
        style={{ aspectRatio: ratio }}
        onClick={togglePlaying}
        onDoubleClick={fill}
        onLoadedMetadata={(event) => {
          const { videoWidth, videoHeight } = event.currentTarget
          if (videoWidth > 0 && videoHeight > 0) setRatio(videoWidth / videoHeight)
        }}
      />
      <div
        {...sizing.pointer}
        role="separator"
        aria-label={t('clip.resize')}
        aria-valuenow={Math.round(placed.size)}
        aria-valuemin={SIZE.least}
        aria-valuemax={SIZE.most}
        title={t('clip.resize')}
        tabIndex={0}
        onKeyDown={sizing.keys}
        className={cn(
          'absolute right-0 bottom-0 cursor-nwse-resize touch-none rounded-tl-md bg-raise p-0.5 text-dim',
          'opacity-0 group-hover/clip:opacity-100 focus-visible:opacity-100',
        )}
      >
        <MoveDiagonal2 aria-hidden className="size-4" />
      </div>
    </section>
  )
}

function HeadButton({
  label,
  icon,
  ...props
}: {
  label: string
  icon: React.ReactNode
  onClick?: () => void
  onKeyDown?: (event: KeyboardEvent) => void
}) {
  return (
    <Button size="icon-xs" variant="icon" aria-label={label} title={label} {...props}>
      {icon}
    </Button>
  )
}

/** A drag from where it began, and the arrows as its keyboard's way. */
function useDrag(
  placed: Placed,
  draw: (next: Placed) => void,
  keep: (next: Placed) => void,
  by: (from: Placed, dx: number, dy: number) => Placed,
) {
  const [from, setFrom] = useState<{ x: number; y: number; placed: Placed } | null>(null)
  const at = (event: PointerEvent, origin: NonNullable<typeof from>): Placed =>
    by(origin.placed, event.clientX - origin.x, event.clientY - origin.y)
  const end = (event: PointerEvent) => {
    if (from === null) return
    setFrom(null)
    keep(at(event, from))
  }
  return {
    pointer: {
      onPointerDown: (event: PointerEvent<HTMLElement>) => {
        // A button of the head is pressed, not dragged by.
        if (event.button !== 0 || (event.target as Element).closest('button') !== null) return
        event.preventDefault()
        event.currentTarget.setPointerCapture(event.pointerId)
        setFrom({ x: event.clientX, y: event.clientY, placed })
      },
      onPointerMove: (event: PointerEvent) => {
        if (from !== null) draw(held(at(event, from)))
      },
      onPointerUp: end,
      onPointerCancel: end,
    },
    keys: (event: KeyboardEvent) => {
      const dx = event.key === 'ArrowLeft' ? -STEP : event.key === 'ArrowRight' ? STEP : 0
      const dy = event.key === 'ArrowUp' ? -STEP : event.key === 'ArrowDown' ? STEP : 0
      if (dx === 0 && dy === 0) return
      event.preventDefault()
      keep(by(placed, dx, dy))
    },
  }
}
