import { useLayoutEffect, useRef, useState, type ReactElement } from 'react'
import { useTranslation } from 'react-i18next'
import {
  BookImage,
  ChevronDown,
  CircleStop,
  CloudDownload,
  CloudUpload,
  FolderInput,
  HardDrive,
  ListChecks,
  TextCursorInput,
  Trash2,
  X,
} from 'lucide-react'
import type { FileEntry } from '@/lib/fileList'
import { formatBytes } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'

/** What several files chosen together can have done to them, each the files
 *  of the choice it fits (v0.201, task 3208). */
export interface Batch {
  /** Sent to the cloud and kept here. */
  send: FileEntry[]
  /** Sent to the cloud, and their places freed once they are there. */
  free: FileEntry[]
  /** Only in the cloud: brought back to their places (v0.263). */
  fetch: FileEntry[]
  /** On their way to the cloud or back, and not past stopping (v0.263). */
  stop: FileEntry[]
  /** Pictures of the folder nothing records: candidates for the cover. */
  candidates: FileEntry[]
  /** Files of the folder the cloud has no copy of: moved into a folder. */
  move: FileEntry[]
  /** Files of the folder on the disk: named again together (v0.263). */
  rename: FileEntry[]
  /** Files of the folder: to the system's recycle bin. */
  bin: FileEntry[]
}

/** The room between two things of the bar, in pixels: its `gap-2`. */
const GAP = 8

/** One gesture of the bar: what it is called, drawn and does. */
interface Gesture {
  key: keyof Batch
  icon: ReactElement
  onClick: () => void
  danger?: boolean
}

/**
 * How many of the gestures, in their order, stand in a bar `room` pixels
 * wide, the rest going under More: all when all fit, else as many as fit
 * beside the More button.
 */
export function fitting(widths: number[], room: number, more: number): number {
  const all = widths.reduce((sum, width) => sum + width + GAP, 0)
  if (all <= room) return widths.length
  let used = more + GAP
  let count = 0
  for (const width of widths) {
    if (used + width + GAP > room) break
    used += width + GAP
    count += 1
  }
  return count
}

/**
 * The bar that stands in for the toolbar while files are chosen: how many
 * and what they take, what can be done to them, and the way out.
 *
 * One row, whatever the card's width (v0.263): the gestures that do not fit
 * beside the count and the way out go under More, in their order, rather
 * than the bar wrapping to two or three rows and pushing the files down as
 * the first one is chosen.
 */
export function SelectionBar({
  chosen,
  shown,
  batch,
  busy,
  onAll,
  onClear,
  onSend,
  onFree,
  onFetch,
  onStop,
  onCandidates,
  onMove,
  onRename,
  onBin,
}: {
  chosen: FileEntry[]
  /** How many files the tab shows: the choice can be widened to all. */
  shown: number
  batch: Batch
  busy: boolean
  onAll: () => void
  onClear: () => void
  onSend: () => void
  onFree: () => void
  onFetch: () => void
  onStop: () => void
  onCandidates: () => void
  onMove: () => void
  onRename: () => void
  onBin: () => void
}) {
  const { t } = useTranslation()
  const size = chosen.reduce((sum, entry) => sum + entry.size, 0)
  const gestures: Gesture[] = (
    [
      { key: 'send', icon: <CloudUpload aria-hidden />, onClick: onSend },
      { key: 'free', icon: <HardDrive aria-hidden />, onClick: onFree },
      { key: 'fetch', icon: <CloudDownload aria-hidden />, onClick: onFetch },
      { key: 'stop', icon: <CircleStop aria-hidden />, onClick: onStop },
      { key: 'candidates', icon: <BookImage aria-hidden />, onClick: onCandidates },
      { key: 'move', icon: <FolderInput aria-hidden />, onClick: onMove },
      { key: 'rename', icon: <TextCursorInput aria-hidden />, onClick: onRename },
      { key: 'bin', icon: <Trash2 aria-hidden />, onClick: onBin, danger: true },
    ] satisfies Gesture[]
  ).filter((gesture) => batch[gesture.key].length > 0)
  // A gesture that fits only some of the files says how many it takes.
  const labelOf = (key: keyof Batch) => {
    const fits = batch[key].length
    return fits === chosen.length
      ? t(`files.select.${key}`)
      : t('files.select.some', { action: t(`files.select.${key}`), count: fits })
  }
  const button = (gesture: Gesture) => (
    <Button
      key={gesture.key}
      size="sm"
      variant={gesture.danger === true ? 'ghost' : 'soft'}
      disabled={busy}
      className={cn('shrink-0', gesture.danger === true && 'text-bad')}
      onClick={gesture.onClick}
    >
      {gesture.icon}
      {labelOf(gesture.key)}
    </Button>
  )
  const moreLabel = t('files.select.more')

  // How many gestures stand in the bar: measured off copies of every one,
  // drawn out of sight, against the room the bar leaves them.
  const bar = useRef<HTMLDivElement>(null)
  const copies = useRef<HTMLDivElement>(null)
  // None until the bar is measured: every gesture stands.
  const [standing, setStanding] = useState<number | null>(null)
  const labels = gestures.map((gesture) => labelOf(gesture.key)).join('\n')
  useLayoutEffect(() => {
    const row = bar.current
    const measured = copies.current
    if (row === null || measured === null) return
    const fit = () => {
      // A bar not laid out yet - or nowhere to lay it - has no room to
      // read: every gesture stands until it has.
      if (row.clientWidth === 0) {
        setStanding(null)
        return
      }
      const widths = [...measured.children].map((one) => (one as HTMLElement).offsetWidth)
      const more = widths.pop() ?? 0
      const fixed = [...row.querySelectorAll<HTMLElement>('[data-bar-fixed]')].reduce(
        (sum, one) => sum + one.offsetWidth + GAP,
        0,
      )
      setStanding(fitting(widths, row.clientWidth - fixed, more))
    }
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(row)
    return () => observer.disconnect()
  }, [labels])

  const inBar = standing === null ? gestures : gestures.slice(0, standing)
  const underMore = standing === null ? [] : gestures.slice(standing)
  return (
    <div className="relative w-full min-w-0">
      <div
        ref={bar}
        role="toolbar"
        aria-label={t('files.select.bar')}
        className="flex min-h-8 w-full min-w-0 items-center gap-2"
      >
        <span
          data-bar-fixed
          className="shrink-0 text-sm whitespace-nowrap text-text tabular-nums"
          role="status"
        >
          {t('files.select.count', { count: chosen.length, size: formatBytes(size) })}
        </span>
        {chosen.length < shown && (
          <Button data-bar-fixed size="sm" variant="ghost" className="shrink-0" onClick={onAll}>
            <ListChecks aria-hidden />
            {t('files.select.all', { count: shown })}
          </Button>
        )}
        {inBar.map(button)}
        {underMore.length > 0 && (
          <Menu>
            <MenuTrigger
              render={<Button size="sm" variant="soft" className="shrink-0" disabled={busy} />}
            >
              {moreLabel}
              <ChevronDown aria-hidden className="opacity-60" />
            </MenuTrigger>
            <MenuPopup align="start">
              {underMore.map((gesture) => (
                <MenuAction
                  icon={gesture.icon}
                  key={gesture.key}
                  tone={gesture.danger === true ? 'danger' : undefined}
                  onClick={gesture.onClick}
                >
                  {labelOf(gesture.key)}
                </MenuAction>
              ))}
            </MenuPopup>
          </Menu>
        )}
        <Button
          data-bar-fixed
          size="sm"
          variant="ghost"
          className="ml-auto shrink-0"
          title={t('files.select.clearKeys')}
          onClick={onClear}
        >
          <X aria-hidden />
          {t('files.select.clear')}
        </Button>
      </div>
      {/* Every gesture and More, drawn out of sight to be measured. */}
      <div
        ref={copies}
        aria-hidden
        inert
        className="pointer-events-none invisible absolute top-0 left-0 flex h-0 gap-2 overflow-hidden whitespace-nowrap"
      >
        {gestures.map(button)}
        <Button size="sm" variant="soft">
          {moreLabel}
          <ChevronDown aria-hidden />
        </Button>
      </div>
    </div>
  )
}
