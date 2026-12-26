import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import {
  ListMusic,
  Pause,
  PictureInPicture2,
  Play,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import { cloudFetch } from '@/lib/api/cloud'
import { clearTheWay, toggleTool, useDock } from '@/lib/dock'
import { placeKey } from '@/lib/cloud'
import {
  closePlayer,
  foldClip,
  pausePlaying,
  playTrack,
  readPlayingTime,
  seekTo,
  setVolume,
  soundThrough,
  togglePlaying,
  trackArrived,
  usePlaying,
  usePlayingTime,
  type Playing,
} from '@/lib/player'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { beyond, stepQueue, useQueue } from '@/lib/queue'
import { say } from '@/lib/toast'
import { Scrubber } from '@/components/AudioPlayer'
import { Button } from '@/components/ui/button'
import { useCommands } from '@/components/ui/commands'
import { isTypingTarget } from '@/components/ui/shortcut'
import { Slider } from '@/components/ui/slider'
import { ClipWindow } from '@/shell/ClipWindow'
import { QueueRunner } from '@/features/listen/QueueRunner'

/** The queue's name among the dock's tools. */
export const QUEUE = 'queue'

/** Further in than this, back is to the beginning of the sound itself. */
const BEGUN = 3

/** What presses itself, or moves, on a space of its own. */
const TAKES_SPACE =
  'button, summary, input, select, textarea, video, audio, [contenteditable], [role=button], ' +
  '[role=slider], [role=checkbox], [role=radio], [role=switch], [role=tab], [role=option], ' +
  '[role=menuitem], [role=combobox], [role=separator]'

/**
 * The window's player (v1.33, ADR 0188): the element everything sounds
 * through, and the bar at the foot of every screen that says what is on -
 * whose it is, which file, how far - and leads back to it.
 *
 * Of one space: another one opened is another desk, and what played on the
 * last is put away with it.
 */
export function PlayerBar({ space }: { space: string | undefined }) {
  const element = useRef<HTMLVideoElement>(null)
  const { track } = usePlaying()

  useEffect(() => {
    const undo = element.current === null ? undefined : soundThrough(element.current)
    return undo
  }, [])
  useEffect(() => closePlayer, [space])

  return (
    <>
      <ClipWindow element={element} />
      <QueueRunner space={space} />
      {track !== null && <Bar track={track} />}
    </>
  )
}

const skip = (): void => {
  stepQueue(1)
}
const before = (): void => {
  if (readPlayingTime() > BEGUN || !stepQueue(-1)) seekTo(0)
}

function Bar({ track }: { track: Playing }) {
  const { t } = useTranslation()
  const { playing, waiting, broken, length, volume, muted, folded } = usePlaying()
  const { about } = track
  const queue = useQueue()
  const { open, tool } = useDock()
  const queued = track.turn !== undefined
  const next = queued && beyond(queue, 1) !== undefined ? skip : undefined
  const back = queued ? before : undefined
  useSystemControls(track, back, next)

  useCommands([
    // Heard below and not by the list: it answers a plain space only where
    // nothing has the focus, and a click on the menu leaves it on a link.
    { id: 'playPause', label: t('keys.action.playPause'), group: t('player.title'), keys: 'Space' },
  ])
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (event.code !== 'Space' || event.defaultPrevented || event.repeat) return
      if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
      const at = event.target instanceof Element ? event.target : null
      if (isTypingTarget(at) || at?.closest(TAKES_SPACE) != null) return
      event.preventDefault()
      togglePlaying()
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  }, [])

  const label = playing ? t('player.pause') : t('player.play', { name: track.name })
  return (
    <section
      aria-label={t('player.title')}
      data-player-bar
      className="flex shrink-0 items-center gap-3 border-t border-line bg-raise px-4 py-2 print:hidden"
    >
      {waiting && <Waiting key={track.path} track={track} />}
      {back !== undefined && (
        <Button
          size="icon-sm"
          variant="icon"
          aria-label={t('listen.back')}
          title={t('listen.back')}
          onClick={back}
        >
          <SkipBack aria-hidden />
        </Button>
      )}
      <Button
        size="icon-md"
        variant="primary"
        className="rounded-full"
        aria-label={label}
        title={label}
        disabled={broken || waiting}
        onClick={togglePlaying}
      >
        {playing ? <Pause aria-hidden /> : <Play aria-hidden />}
      </Button>
      {queued && (
        <Button
          size="icon-sm"
          variant="icon"
          disabled={next === undefined}
          aria-label={t('listen.forward')}
          title={t('listen.forward')}
          onClick={next}
        >
          <SkipForward aria-hidden />
        </Button>
      )}
      <div className="flex w-56 min-w-0 shrink flex-col leading-tight">
        <Link
          to={about.to}
          onClick={clearTheWay}
          className="truncate text-sm font-medium text-text"
          title={t('player.open', { title: about.title })}
        >
          {about.title}
        </Link>
        <span className="truncate text-xs text-dim" title={track.name}>
          {track.name}
        </span>
      </div>
      {broken ? (
        <span role="status" className="flex-1 text-xs text-bad">
          {t('player.broken')}
        </span>
      ) : waiting ? (
        <span role="status" className="flex-1 text-xs text-dim">
          {t('player.waiting')}
        </span>
      ) : (
        <Scrubber loaded length={length} onSeek={seekTo} />
      )}
      {track.clip === true && folded && (
        <Button
          size="icon-sm"
          variant="icon"
          aria-label={t('clip.show')}
          title={t('clip.show')}
          onClick={() => foldClip(false)}
        >
          <PictureInPicture2 aria-hidden />
        </Button>
      )}
      <Button
        size="icon-sm"
        variant="icon"
        aria-pressed={muted}
        aria-label={t('player.mute')}
        title={t('player.mute')}
        onClick={() => setVolume(volume, !muted)}
      >
        {muted || volume === 0 ? <VolumeX aria-hidden /> : <Volume2 aria-hidden />}
      </Button>
      <Slider
        value={muted ? 0 : volume}
        min={0}
        max={1}
        step={0.05}
        aria-label={t('player.volume')}
        getValueText={(_, value) => `${Math.round(value * 100)}%`}
        onValueChange={(next) => {
          const to = typeof next === 'number' ? next : next[0]
          if (to !== undefined) setVolume(to)
        }}
        className="w-20 shrink-0"
      />
      <Button
        size="icon-sm"
        variant={open && tool === QUEUE ? 'soft' : 'icon'}
        aria-pressed={open && tool === QUEUE}
        aria-label={t('listen.title')}
        title={t('listen.title')}
        onClick={() => toggleTool(QUEUE)}
      >
        <ListMusic aria-hidden />
      </Button>
      <Button
        size="icon-sm"
        variant="icon"
        aria-label={t('player.close')}
        title={t('player.close')}
        onClick={closePlayer}
      >
        <X aria-hidden />
      </Button>
    </section>
  )
}

/**
 * A file only the cloud holds, on its way: asked for once, and played when
 * the cloud says it is back in its place. One that would not come is said,
 * and the player is put away rather than left waiting for good.
 */
function Waiting({ track }: { track: Playing }) {
  const { t, i18n } = useTranslation()
  const workId = track.about.workId ?? ''
  const { mutate, isSuccess, data } = useAppMutation({
    mutationFn: () => cloudFetch([track.path], i18n.language),
    failure: 'cloud.fetchFailed',
    refresh: [keys.cloudTransfers, keys.workCloud(workId)],
    onError: (cause) => {
      say.failedTo(t('cloud.fetchFailed'), cause)
      closePlayer()
    },
  })
  useEffect(() => mutate(), [mutate])

  const cloud = useQuery({ ...queries.workCloud(workId), enabled: isSuccess })
  const transfers = useQuery({ ...queries.cloudTransfers(), enabled: isSuccess })
  const place = placeKey(track.path)
  const mark = cloud.data?.marks.find((one) => placeKey(one.path) === place)
  const going = transfers.data?.find(
    (one) => one.path !== undefined && placeKey(one.path) === place,
  )
  const here = isSuccess && !cloud.isFetching && cloud.isSuccess && mark?.standing !== 'onlyThere'
  // Asked for and not taken into the queue: nothing of it is on the way.
  const refused =
    isSuccess &&
    data.count === 0 &&
    transfers.isSuccess &&
    !cloud.isFetching &&
    !transfers.isFetching &&
    going === undefined
  const failed = refused || (going?.state === 'failed' && !transfers.isFetching)
  useEffect(() => {
    if (here) trackArrived()
    else if (failed) {
      say.warn(t('player.notBack', { name: track.name }))
      closePlayer()
    }
  }, [here, failed, t, track.name])
  return null
}

/** The keyboard's media keys, a headset's button, the system's own panel. */
function useSystemControls(
  track: Playing,
  back: (() => void) | undefined,
  next: (() => void) | undefined,
): void {
  const { playing, length } = usePlaying()
  const time = Math.floor(usePlayingTime())
  const { name, about } = track

  useEffect(() => {
    const { mediaSession } = navigator as Partial<Navigator>
    if (mediaSession === undefined || typeof MediaMetadata === 'undefined') return undefined
    mediaSession.metadata = new MediaMetadata({ title: about.title, artist: name })
    const ways: [MediaSessionAction, MediaSessionActionHandler][] = [
      ['play', () => playTrack(track)],
      ['pause', pausePlaying],
      ['stop', closePlayer],
      ['seekto', ({ seekTime }) => seekTime != null && seekTo(seekTime)],
    ]
    if (back !== undefined) ways.push(['previoustrack', back])
    if (next !== undefined) ways.push(['nexttrack', next])
    for (const [action, way] of ways) mediaSession.setActionHandler(action, way)
    return () => {
      mediaSession.metadata = null
      for (const [action] of ways) mediaSession.setActionHandler(action, null)
    }
  }, [track, name, about.title, back, next])

  useEffect(() => {
    const { mediaSession } = navigator as Partial<Navigator>
    if (mediaSession === undefined) return
    mediaSession.playbackState = playing ? 'playing' : 'paused'
    if (length > 0 && time <= length) {
      mediaSession.setPositionState({ duration: length, position: time, playbackRate: 1 })
    }
  }, [playing, length, time])
}
