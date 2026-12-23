import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronDown, CloudDownload, Music, Pause, Play } from 'lucide-react'
import { fileSrc } from '@/lib/api/assets'
import {
  clock,
  playTrack,
  seekTo,
  togglePlaying,
  usePlaying,
  usePlayingTime,
  type About,
  type Track,
} from '@/lib/player'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'
import { Slider } from '@/components/ui/slider'

/**
 * The sounds of one thing - a take's files, a trial's takes: a button, the
 * name, a bar to scrub along, and the time.
 *
 * It sounds through the window's one player (v1.33), so what is started here
 * goes on when the screen is left, and is seen here as what it is: the bar
 * moves only while it is this very file that is loaded. Until then the file
 * itself is asked how long it is, and nothing more of it is read.
 *
 * `selected` and `onSelect` are the caller's, so that something else on the
 * screen can choose which of the sounds it is.
 */
export function AudioPlayer({
  tracks,
  about,
  selected,
  onSelect,
  className,
}: {
  tracks: Track[]
  about: About
  selected: string
  onSelect: (path: string) => void
  className?: string
}) {
  const { t } = useTranslation()
  const player = usePlaying()
  const track = tracks.find((one) => one.path === selected) ?? tracks[0]
  const [known, setKnown] = useState({ path: '', length: 0, broken: false })
  if (track === undefined) return null

  const loaded = player.track?.path === track.path
  const said = known.path === track.path ? known : { length: 0, broken: false }
  const length = loaded && player.length > 0 ? player.length : said.length
  const broken = loaded ? player.broken : said.broken
  const playing = loaded && player.playing
  const label = playing ? t('player.pause') : t('player.play', { name: track.name })

  return (
    <div className={cn('flex min-w-0 items-center gap-2', className)}>
      {!loaded && track.away !== true && (
        <audio
          src={fileSrc(track.path)}
          preload="metadata"
          onDurationChange={(event) => {
            const { duration } = event.currentTarget
            setKnown({
              path: track.path,
              length: Number.isFinite(duration) ? duration : 0,
              broken: false,
            })
          }}
          onError={() => setKnown({ path: track.path, length: 0, broken: true })}
        />
      )}
      <Button
        size="icon-sm"
        variant={playing ? 'primary' : 'soft'}
        aria-label={label}
        title={label}
        disabled={broken || (loaded && player.waiting)}
        onClick={() => (loaded ? togglePlaying() : playTrack({ ...track, about }))}
      >
        {playing ? <Pause aria-hidden /> : <Play aria-hidden />}
      </Button>

      <TrackName tracks={tracks} track={track} onSelect={onSelect} />

      {broken ? (
        <span className="text-xs text-bad">{t('player.broken')}</span>
      ) : loaded && player.waiting ? (
        <span className="text-xs text-dim">{t('player.waiting')}</span>
      ) : (
        <Scrubber
          loaded={loaded}
          length={length}
          // Pressed along a sound that is not on yet: it starts from there.
          onSeek={(at) => (loaded ? seekTo(at) : playTrack({ ...track, about }, at))}
        />
      )}
    </div>
  )
}

/** The name of what is chosen, and the others behind it when there are any. */
function TrackName({
  tracks,
  track,
  onSelect,
}: {
  tracks: readonly Track[]
  track: Track
  onSelect: (path: string) => void
}) {
  const { t } = useTranslation()
  if (tracks.length < 2) {
    return (
      <span className="max-w-64 min-w-0 truncate px-1 text-sm" title={track.where}>
        {track.name}
      </span>
    )
  }
  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            size="sm"
            variant="icon"
            className="max-w-64 min-w-0 text-text"
            title={t('player.choose')}
          />
        }
      >
        <span className="truncate">{track.name}</span>
        <ChevronDown aria-hidden />
      </MenuTrigger>
      <MenuPopup align="start">
        {tracks.map((one) => (
          <MenuAction
            icon={one.away === true ? CloudDownload : Music}
            key={one.path}
            title={one.away === true ? t('player.away') : undefined}
            onClick={() => onSelect(one.path)}
          >
            <span className={cn('truncate', one.path === track.path && 'font-semibold')}>
              {one.name}
            </span>
            <span className="ml-auto truncate pl-3 text-xs text-faint">{one.where}</span>
          </MenuAction>
        ))}
      </MenuPopup>
    </Menu>
  )
}

/** The bar and the time; dowel's slider, so the arrows, Home and End and a
 *  press anywhere along it work as a slider's do. */
export function Scrubber({
  loaded,
  length,
  onSeek,
}: {
  loaded: boolean
  length: number
  onSeek: (at: number) => void
}) {
  const { t } = useTranslation()
  const at = usePlayingTime()
  const time = loaded ? at : 0
  return (
    <>
      <Slider
        value={time}
        min={0}
        max={length > 0 ? length : 1}
        step={0.1}
        disabled={length === 0}
        aria-label={t('player.position')}
        getValueText={(_, value) => t('player.at', { time: clock(value), length: clock(length) })}
        onValueChange={(next) => {
          // One thumb, so one number; dowel's type allows a range too.
          const to = typeof next === 'number' ? next : next[0]
          if (to !== undefined) onSeek(to)
        }}
        className="min-w-24 flex-1"
      />
      <span className="shrink-0 font-mono text-xs text-dim tabular-nums">
        {clock(time)} / {length > 0 ? clock(length) : '–:––'}
      </span>
    </>
  )
}
