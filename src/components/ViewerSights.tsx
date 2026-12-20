import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import { useQuery } from '@tanstack/react-query'
import { ImageUp, Minus, Plus } from 'lucide-react'
import { fileSrc } from '@/lib/api/assets'
import { readMediaFacts, readTextFile } from '@/lib/api/folders'
import type { MediaFacts } from '@/lib/api/types'
import { isGhost, mayHavePicture } from '@/lib/cloud'
import { pressOut } from '@/lib/dragOut'
import { humanError } from '@/lib/errors'
import { sightOf } from '@/lib/fileList'
import { formatBytes, formatMoment, formatNumber } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import type { Shown } from '@/lib/shown'
import { formatSeconds } from '@/lib/timecode'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { frameOf, type Frame } from '@/lib/videoFrame'
import { Button } from '@/components/ui/button'
import { CopyButton } from '@/components/ui/copy-button'
import { Skeleton } from '@/components/ui/skeleton'
import { Select } from '@/components/AppSelect'
import { RowContextMenu, type RowAction } from '@/components/RowMenu'

/*
 * What the viewer draws of a file, one drawing for each kind of it: a
 * picture, a clip, a text, a document, and - for what the window cannot
 * draw - what is known of it. `Viewer` is the window they stand in.
 */

/** The steps a picture is enlarged by. */
const ZOOMS = [0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4] as const
/** How fast a clip may play. */
const SPEEDS = ['0.5', '0.75', '1', '1.25', '1.5', '2'] as const

interface SightProps {
  entry: Shown
  /** Make the frame a clip is stopped at a picture of its own. */
  onFrame?: (frame: Frame) => void
  /** A clip plays as it opens, over and over: a loop is judged by its seam. */
  loops?: boolean
  /** What the right button offers on a picture. */
  actions: RowAction[]
}

/** What is shown of one file. */
export function Sight({ entry, onFrame, loops, actions }: SightProps) {
  if (isGhost(entry)) return <InCloud entry={entry} />
  switch (sightOf(entry)) {
    case 'image':
      return <Picture entry={entry} actions={actions} />
    case 'video':
      return <Clip entry={entry} onFrame={onFrame} loops={loops} />
    case 'text':
      return <Text entry={entry} />
    case 'pdf':
      return <Document entry={entry} />
    case 'sound':
    case 'other':
      return <Known entry={entry} />
  }
}

/** The line under what is shown: what the file is, in numbers. */
function Facts({ entry, extra }: { entry: Shown; extra?: string }) {
  return (
    <p className="shrink-0 font-mono text-xs text-faint">
      {[
        extra,
        entry.size === undefined ? undefined : formatBytes(entry.size),
        entry.modified === undefined ? undefined : formatMoment(entry.modified),
      ]
        .filter((one) => one !== undefined)
        .join(' · ')}
    </p>
  )
}

/**
 * A picture: fitted to the window when it opens, and enlarged from there -
 * by the buttons or the wheel - up to four times its own size, scrolled
 * inside its frame, and dragged about in it with the mouse (v0.172): an
 * enlarged picture is looked over by taking hold of it, the way every viewer
 * does, not by working two scrollbars.
 *
 * Fitted, there is nothing to look over, and the same press takes the file
 * out of the window (v0.247), as it does on a thumbnail.
 */
function Picture({ entry, actions }: Pick<SightProps, 'entry' | 'actions'>) {
  const { t } = useTranslation()
  // `null` is "fitted to the frame"; a number is a share of its own size.
  const [zoom, setZoom] = useState<number | null>(null)
  const [size, setSize] = useState<{ width: number; height: number } | null>(null)
  const frame = useRef<HTMLDivElement>(null)
  // Where a drag took hold: the pointer, and how far the frame was scrolled.
  const held = useRef<{ x: number; y: number; left: number; top: number } | null>(null)
  const [dragging, setDragging] = useState(false)

  /** The share of its own size the picture is drawn at while fitted. */
  const fitted = () => {
    const box = frame.current
    if (box === null || size === null) return 1
    return Math.min(1, box.clientWidth / size.width, box.clientHeight / size.height)
  }
  const step = (direction: 1 | -1) => {
    const now = zoom ?? fitted()
    const next =
      direction === 1
        ? ZOOMS.find((one) => one > now + 0.001)
        : [...ZOOMS].reverse().find((one) => one < now - 0.001)
    if (next !== undefined) setZoom(next)
  }

  return (
    <>
      <RowContextMenu
        actions={actions}
        render={
          <div
            ref={frame}
            className={cn(
              'flex min-h-0 flex-1 rounded-md bg-bg',
              zoom === null
                ? 'items-center justify-center overflow-hidden ring-in'
                : ['overflow-auto', dragging ? 'cursor-grabbing select-none' : 'cursor-grab'],
            )}
            onWheel={(event) => {
              if (!event.ctrlKey) return
              step(event.deltaY < 0 ? 1 : -1)
            }}
            // Taken hold of by the main button of a mouse or a pen; a finger
            // scrolls the frame by itself. Held by the pointer's capture, so a
            // drag that leaves the frame keeps going until it is let go.
            onPointerDown={(event) => {
              const box = frame.current
              if (zoom === null) pressOut(event, entry.path, true)
              if (zoom === null || box === null || event.button !== 0) return
              if (event.pointerType === 'touch') return
              held.current = {
                x: event.clientX,
                y: event.clientY,
                left: box.scrollLeft,
                top: box.scrollTop,
              }
              box.setPointerCapture(event.pointerId)
              setDragging(true)
            }}
            onPointerMove={(event) => {
              const box = frame.current
              const from = held.current
              if (box === null || from === null) return
              box.scrollLeft = from.left - (event.clientX - from.x)
              box.scrollTop = from.top - (event.clientY - from.y)
            }}
            onPointerUp={(event) => {
              held.current = null
              setDragging(false)
              frame.current?.releasePointerCapture(event.pointerId)
            }}
            onPointerCancel={() => {
              held.current = null
              setDragging(false)
            }}
          />
        }
      >
        <img
          src={fileSrc(entry.path)}
          alt={entry.name}
          draggable={false}
          onLoad={(event) =>
            setSize({
              width: event.currentTarget.naturalWidth,
              height: event.currentTarget.naturalHeight,
            })
          }
          style={
            zoom === null || size === null
              ? undefined
              : { width: size.width * zoom, height: size.height * zoom }
          }
          className={cn(
            zoom === null ? 'max-h-full max-w-full object-contain' : 'm-auto max-w-none shrink-0',
          )}
        />
      </RowContextMenu>
      <div className="flex shrink-0 flex-wrap items-center gap-2">
        <Facts
          entry={entry}
          extra={size === null ? undefined : `${String(size.width)}×${String(size.height)}`}
        />
        <span className="ml-auto flex items-center gap-1">
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={t('viewer.zoomOut')}
            title={t('viewer.zoomOut')}
            onClick={() => step(-1)}
          >
            <Minus aria-hidden />
          </Button>
          <span className="w-12 text-center font-mono text-xs text-dim tabular-nums">
            {zoom === null ? t('viewer.fit') : `${String(Math.round(zoom * 100))}%`}
          </span>
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={t('viewer.zoomIn')}
            title={t('viewer.zoomIn')}
            onClick={() => step(1)}
          >
            <Plus aria-hidden />
          </Button>
          <Button size="sm" disabled={zoom === null} onClick={() => setZoom(null)}>
            {t('viewer.fit')}
          </Button>
          <Button size="sm" disabled={zoom === 1} onClick={() => setZoom(1)}>
            {t('viewer.actual')}
          </Button>
        </span>
      </div>
    </>
  )
}

/** A clip, with its sound, its own controls - seeking, the whole screen -
 *  and how fast it plays. */
function Clip({ entry, onFrame, loops = false }: Pick<SightProps, 'entry' | 'onFrame' | 'loops'>) {
  const { t } = useTranslation()
  const [speed, setSpeed] = useState<string>('1')
  const video = useRef<HTMLVideoElement>(null)
  useEffect(() => {
    if (video.current !== null) video.current.playbackRate = Number(speed)
  }, [speed])
  // What the header says, and what the window learnt by opening the clip:
  // the header is read first, the element fills what a container this does
  // not read leaves out.
  const header = useMediaFacts(entry)
  const [seen, setSeen] = useState<Partial<MediaFacts>>({})
  const facts = { ...seen, ...withoutNothing(header.data) }

  return (
    <>
      <div className="flex min-h-0 flex-1 items-center justify-center rounded-md bg-bg">
        <video
          ref={video}
          src={fileSrc(entry.path)}
          // Read as a picture the window may hand over, for its frame.
          crossOrigin="anonymous"
          controls
          autoPlay={loops}
          loop={loops}
          aria-label={entry.name}
          className="max-h-full max-w-full"
          onLoadedMetadata={(event) => {
            const { videoWidth, videoHeight, duration } = event.currentTarget
            setSeen({
              width: videoWidth > 0 ? videoWidth : null,
              height: videoHeight > 0 ? videoHeight : null,
              duration_ms: Number.isFinite(duration) ? Math.round(duration * 1000) : null,
            })
          }}
        />
      </div>
      <div className="flex shrink-0 flex-wrap items-center gap-2">
        <Facts entry={entry} extra={clipSaid(facts)} />
        {onFrame !== undefined && (
          <Button
            size="sm"
            className="ml-auto"
            disabled={facts.width === null || facts.width === undefined}
            onClick={() => {
              const shown = video.current
              if (shown === null) return
              shown.pause()
              frameOf(shown, entry.name).then(
                (frame) => (frame === null ? say.warn(t('viewer.frameFailed')) : onFrame(frame)),
                (cause: unknown) => say.failedTo(t('viewer.frameFailed'), cause),
              )
            }}
          >
            <ImageUp aria-hidden />
            {t('viewer.frameCover')}
          </Button>
        )}
        <span
          className={cn(
            'flex items-center gap-2 text-xs text-dim',
            onFrame === undefined && 'ml-auto',
          )}
        >
          {t('viewer.speed')}
          <Select
            className="w-24"
            aria-label={t('viewer.speed')}
            value={speed}
            onChange={setSpeed}
            options={SPEEDS.map((one) => ({ value: one, label: `${one}×` }))}
          />
        </span>
      </div>
    </>
  )
}

/**
 * A file only the cloud holds (v0.221): the large picture its cloud keeps,
 * asked for as it opens, the small one standing in until it comes. A file
 * the cloud keeps no picture of - a sound, a text - is said in words, with
 * what is known of it.
 */
function InCloud({ entry }: { entry: Shown }) {
  const { t, i18n } = useTranslation()
  const drawable = mayHavePicture(entry)
  const large = useQuery({
    ...queries.cloudPicture(entry.path, i18n.language),
    enabled: drawable,
  })
  const [size, setSize] = useState<{ width: number; height: number } | null>(null)
  const picture = drawable ? large.data : null
  const small = entry.preview
  const waiting = drawable && large.isPending

  let shown: ReactNode
  if (typeof picture === 'string') {
    shown = (
      <img
        src={fileSrc(picture)}
        alt={entry.name}
        draggable={false}
        onLoad={(event) =>
          setSize({
            width: event.currentTarget.naturalWidth,
            height: event.currentTarget.naturalHeight,
          })
        }
        className="max-h-full max-w-full object-contain"
      />
    )
  } else if ((waiting || large.isError) && small !== undefined) {
    shown = (
      <img
        src={fileSrc(small)}
        alt={entry.name}
        draggable={false}
        className="max-h-full max-w-full object-contain grayscale"
      />
    )
  } else if (waiting) {
    shown = <Skeleton className="size-full" />
  } else {
    shown = <NoPicture entry={entry} />
  }

  const said = waiting
    ? t('viewer.cloudAsking')
    : typeof picture === 'string'
      ? [
          t('viewer.cloudPicture'),
          size === null ? undefined : `${String(size.width)}×${String(size.height)}`,
        ]
          .filter((one) => one !== undefined)
          .join(' · ')
      : t('viewer.cloudOnly')
  return (
    <>
      <div className="flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-md bg-bg ring-in">
        {shown}
      </div>
      {large.isError && (
        <p role="alert" className="shrink-0 text-sm text-bad">
          {humanError(large.error)}
        </p>
      )}
      <Facts entry={entry} extra={said} />
    </>
  )
}

/** How large a file is, where that is known. */
function sizeRow(entry: Shown, t: TFunction): [string, string][] {
  return entry.size === undefined ? [] : [[t('files.column.size'), formatBytes(entry.size)]]
}

/** What is known of a file only the cloud holds, which it keeps no picture
 *  of: its name, its kind, its size and where it goes when it comes back. */
function NoPicture({ entry }: { entry: Shown }) {
  const { t } = useTranslation()
  const rows: [string, string][] = [
    [t('files.column.name'), entry.name],
    [t('files.column.type'), t(`files.category.${entry.category}`)],
    ...sizeRow(entry, t),
    [t('viewer.path'), entry.path],
  ]
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3">
      <p className="text-sm text-dim">{t('viewer.cloudNoPicture')}</p>
      <dl className="grid max-w-full grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-sm">
        {rows.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-faint">{label}</dt>
            <dd className="selectable min-w-0 break-all">{value}</dd>
          </div>
        ))}
      </dl>
    </div>
  )
}

/** A text: a lyric, subtitles, notes - read through the backend, which
 *  reads only so much of a file and only where kilna looks. */
function Text({ entry }: { entry: Shown }) {
  const { t } = useTranslation()
  const text = useQuery({
    queryKey: ['assets', 'text', entry.path, entry.modified ?? ''],
    queryFn: () => readTextFile(entry.path),
  })

  if (text.isPending) return <Skeleton className="min-h-0 w-full flex-1" />
  if (text.isError) {
    return (
      <>
        <p role="alert" className="text-sm text-bad">
          {humanError(text.error)}
        </p>
        <Known entry={entry} />
      </>
    )
  }
  return (
    <>
      <pre className="selectable min-h-0 flex-1 overflow-auto rounded-md border border-line bg-bg p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap">
        {text.data.text}
      </pre>
      <div className="flex shrink-0 flex-wrap items-center gap-2">
        <Facts entry={entry} extra={text.data.truncated ? t('viewer.truncated') : undefined} />
        <CopyButton
          className="ml-auto"
          value={text.data.text}
          label={t('viewer.copyText')}
          copiedLabel={t('viewer.textCopied')}
        />
      </div>
    </>
  )
}

/** A document, drawn by the window's own reader where it has one. */
function Document({ entry }: { entry: Shown }) {
  return (
    <>
      <iframe
        src={fileSrc(entry.path)}
        title={entry.name}
        className="min-h-0 w-full flex-1 rounded-md border border-line bg-bg"
      />
      <Facts entry={entry} />
    </>
  )
}

/** What a clip or a sound says of itself in its header, read once for a
 *  file as it is now (v0.202). A header that cannot be read says nothing:
 *  the line under the file is a help, never a reason for an error. */
function useMediaFacts(entry: Shown, enabled = true) {
  return useQuery({
    queryKey: ['assets', 'media', entry.path, entry.modified ?? ''],
    queryFn: () => readMediaFacts(entry.path),
    enabled,
    staleTime: Infinity,
    retry: false,
  })
}

/** The facts a header gave, without the ones it did not. */
function withoutNothing(facts: MediaFacts | undefined): Partial<MediaFacts> {
  if (facts === undefined) return {}
  return Object.fromEntries(
    Object.entries(facts).filter(([, value]) => value !== null),
  ) as Partial<MediaFacts>
}

/** How long a clip or a sound runs, as a player says it: `2:05`. */
function lengthOf(facts: Partial<MediaFacts>): string | undefined {
  const ms = facts.duration_ms
  return ms === null || ms === undefined ? undefined : formatSeconds(Math.round(ms / 1000))
}

/** How a clip or a sound is encoded: its picture's, then its sound's. */
function encodingOf(facts: Partial<MediaFacts>): string | undefined {
  const said = [facts.video, facts.audio].filter((one) => one !== null && one !== undefined)
  return said.length === 0 ? undefined : said.join(' · ')
}

/** The size of a clip's picture: `1920×1080`. */
function sizeOf(facts: Partial<MediaFacts>): string | undefined {
  const { width, height } = facts
  if (width === null || width === undefined || height === null || height === undefined) {
    return undefined
  }
  return `${String(width)}×${String(height)}`
}

/** The line under a clip: its picture, how long it runs, how it is encoded. */
function clipSaid(facts: Partial<MediaFacts>): string | undefined {
  const said = [sizeOf(facts), lengthOf(facts), encodingOf(facts)].filter(
    (one) => one !== undefined,
  )
  return said.length === 0 ? undefined : said.join(' · ')
}

/** A sound in words: `48 kHz · stereo · 24-bit`. */
function soundOf(facts: Partial<MediaFacts>, t: TFunction): string | undefined {
  const { sample_rate: rate, channels, bits } = facts
  const said = [
    rate === null || rate === undefined
      ? undefined
      : t('viewer.kilohertz', { rate: formatNumber(rate / 1000, rate % 1000 === 0 ? 0 : 1) }),
    channels === null || channels === undefined
      ? undefined
      : channels === 1
        ? t('viewer.mono')
        : channels === 2
          ? t('viewer.stereo')
          : t('viewer.channels', { count: channels }),
    bits === null || bits === undefined ? undefined : t('viewer.bits', { count: bits }),
  ].filter((one) => one !== undefined)
  return said.length === 0 ? undefined : said.join(' · ')
}

/** The rows a media file's header adds to what is known of it. */
function mediaRows(facts: MediaFacts | undefined, t: TFunction): [string, string][] {
  if (facts === undefined) return []
  const rows: [string, string | undefined][] = [
    [t('viewer.length'), lengthOf(facts)],
    [t('viewer.frame'), sizeOf(facts)],
    [t('viewer.encoding'), encodingOf(facts)],
    [t('viewer.sound'), soundOf(facts, t)],
  ]
  return rows.filter((row): row is [string, string] => row[1] !== undefined)
}

/** What is known of a file the window cannot draw: its name, its kind, its
 *  size, when it changed and where it lies. */
function Known({ entry }: { entry: Shown }) {
  const { t } = useTranslation()
  const media = useMediaFacts(entry, entry.category === 'audio' || entry.category === 'video')
  const rows: [string, string][] = [
    [t('files.column.name'), entry.name],
    [t('files.column.type'), t(`files.category.${entry.category}`)],
    ...mediaRows(media.data, t),
    ...sizeRow(entry, t),
    ...(entry.modified === undefined
      ? []
      : ([[t('files.column.modified'), formatMoment(entry.modified)]] as [string, string][])),
    [t('viewer.path'), entry.path],
  ]
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3">
      <p className="text-sm text-dim">{t('viewer.notDrawn')}</p>
      <dl className="grid max-w-full grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-sm">
        {rows.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-faint">{label}</dt>
            <dd className="selectable min-w-0 break-all">{value}</dd>
          </div>
        ))}
      </dl>
    </div>
  )
}
