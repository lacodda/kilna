import { useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Pause, Play } from 'lucide-react'
import { cn } from 'dowel-ui'
import { fileSrc } from '@/lib/api/assets'
import { nameOf } from '@/lib/media'
import { formatSeconds } from '@/lib/timecode'
import { say } from '@/lib/toast'
import { Slider } from '@/components/ui/slider'
import { TileButton } from '@/components/ui/tile-button'

/** The second a build stands on before it is played: the ground has drifted
 *  in by then and the first words are lit, where the very first frame is
 *  often dark. */
const POSTER_AT = 1

/**
 * The short as it was built, played where it stands (v0.267): a frame of it
 * for a poster, the mark of play under the pointer or the focus, and a press
 * anywhere on it to play and to pause. The line under it seeks.
 */
export function BuiltShort({ file }: { file: string }) {
  const { t } = useTranslation()
  const video = useRef<HTMLVideoElement>(null)
  const [playing, setPlaying] = useState(false)
  // Until it is first played it shows its poster, and plays from the start.
  const [begun, setBegun] = useState(false)
  const [length, setLength] = useState(0)
  const [at, setAt] = useState(0)

  const posterOf = (duration: number) => Math.min(POSTER_AT, duration / 3)

  const press = () => {
    const player = video.current
    if (player === null) return
    if (!player.paused) {
      player.pause()
      return
    }
    if (!begun) {
      player.currentTime = 0
      setBegun(true)
    }
    player.play().catch((cause: unknown) => {
      // A pause that comes before the play has started ends it: no failure.
      if (cause instanceof DOMException && cause.name === 'AbortError') return
      say.failed(cause)
    })
  }

  const seek = (second: number) => {
    if (video.current === null) return
    video.current.currentTime = second
    setBegun(true)
    setAt(second)
  }

  return (
    <>
      <TileButton
        aria-label={t(playing ? 'shorts.pauseBuilt' : 'shorts.playBuilt', { name: nameOf(file) })}
        className="group/built aspect-[9/16] w-full rounded-lg"
        onClick={press}
      >
        <video
          ref={video}
          preload="metadata"
          playsInline
          src={fileSrc(file)}
          aria-label={t('shorts.builtFile', { name: nameOf(file) })}
          className="size-full object-contain"
          onLoadedMetadata={(event) => {
            const { duration } = event.currentTarget
            if (!Number.isFinite(duration)) return
            setLength(duration)
            event.currentTarget.currentTime = posterOf(duration)
          }}
          onTimeUpdate={(event) => setAt(event.currentTarget.currentTime)}
          onPlay={() => setPlaying(true)}
          onPause={() => setPlaying(false)}
          onEnded={(event) => {
            setPlaying(false)
            setBegun(false)
            event.currentTarget.currentTime = posterOf(event.currentTarget.duration)
          }}
        />
        <span
          aria-hidden
          data-mark={playing ? 'pause' : 'play'}
          className={cn(
            'absolute inset-0 grid place-items-center bg-bg/35 opacity-0 transition-opacity motion-reduce:transition-none',
            'group-hover/built:opacity-100 group-focus-visible/built:opacity-100',
            // Where nothing hovers, a film at rest still says it can be played.
            !playing && 'pointer-coarse:opacity-100',
          )}
        >
          <span className="grid size-16 place-items-center rounded-full border border-line-2 bg-bg/80 text-text">
            {playing ? (
              <Pause className="size-7 fill-current" />
            ) : (
              <Play className="size-7 translate-x-0.5 fill-current" />
            )}
          </span>
        </span>
        {length > 0 && (
          <span className="absolute bottom-2 left-2 rounded bg-bg/80 px-1.5 font-mono text-2xs text-text">
            {begun
              ? `${formatSeconds(Math.floor(at))} / ${formatSeconds(Math.floor(length))}`
              : formatSeconds(Math.floor(length))}
          </span>
        )}
      </TileButton>
      <Slider
        aria-label={t('shorts.seekBuilt')}
        min={0}
        max={Math.max(length, 0.1)}
        step={0.1}
        disabled={length === 0}
        value={begun ? Math.min(at, length) : 0}
        onValueChange={(value) => seek(typeof value === 'number' ? value : (value[0] ?? 0))}
      />
    </>
  )
}
