import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { BookImage, CloudUpload, FolderInput, ListChecks, Trash2, X } from 'lucide-react'
import type { FileEntry } from '@/lib/fileList'
import { formatBytes } from '@/lib/format'
import { Button } from '@/components/ui/button'

/** What several files chosen together can have done to them, each the files
 *  of the choice it fits (v0.201, task 3208). */
export interface Batch {
  /** Sent to the cloud and kept here. */
  send: FileEntry[]
  /** Sent to the cloud, and their places freed once they are there. */
  free: FileEntry[]
  /** Pictures of the folder nothing records: candidates for the cover. */
  candidates: FileEntry[]
  /** Files of the folder the cloud has no copy of: moved into a folder. */
  move: FileEntry[]
  /** Files of the folder: to the system's recycle bin. */
  bin: FileEntry[]
}

/**
 * The bar that stands in for the toolbar while files are chosen: how many
 * and what they take, what can be done to them, and the way out. It is the
 * toolbar's height, so the list under it does not move when the first file
 * is chosen and the bar comes.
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
  onCandidates,
  onMove,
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
  onCandidates: () => void
  onMove: () => void
  onBin: () => void
}) {
  const { t } = useTranslation()
  const size = chosen.reduce((sum, entry) => sum + entry.size, 0)
  // A gesture that fits only some of the files says how many it takes.
  const action = (
    key: keyof Batch,
    icon: ReactNode,
    onClick: () => void,
    danger = false,
  ): ReactNode => {
    const fits = batch[key].length
    if (fits === 0) return null
    return (
      <Button
        key={key}
        size="sm"
        variant={danger ? 'ghost' : 'soft'}
        disabled={busy}
        className={danger ? 'text-bad' : undefined}
        onClick={onClick}
      >
        {icon}
        {fits === chosen.length
          ? t(`files.select.${key}`)
          : t('files.select.some', { action: t(`files.select.${key}`), count: fits })}
      </Button>
    )
  }
  return (
    <div
      role="toolbar"
      aria-label={t('files.select.bar')}
      className="flex min-h-8 w-full flex-wrap items-center gap-2"
    >
      <span className="text-sm text-text tabular-nums" role="status">
        {t('files.select.count', { count: chosen.length, size: formatBytes(size) })}
      </span>
      {chosen.length < shown && (
        <Button size="sm" variant="ghost" onClick={onAll}>
          <ListChecks aria-hidden />
          {t('files.select.all', { count: shown })}
        </Button>
      )}
      <span className="flex flex-wrap items-center gap-2">
        {action('send', <CloudUpload aria-hidden />, onSend)}
        {action('free', <CloudUpload aria-hidden />, onFree)}
        {action('candidates', <BookImage aria-hidden />, onCandidates)}
        {action('move', <FolderInput aria-hidden />, onMove)}
        {action('bin', <Trash2 aria-hidden />, onBin, true)}
      </span>
      <Button
        size="sm"
        variant="ghost"
        className="ml-auto"
        title={t('files.select.clearKeys')}
        onClick={onClear}
      >
        <X aria-hidden />
        {t('files.select.clear')}
      </Button>
    </div>
  )
}
