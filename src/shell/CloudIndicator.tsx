import { useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { TFunction } from 'i18next'
import { Cloud, CloudCheck, CloudExclamationPoint, CloudOff, Pause } from 'lucide-react'
import type { CloudStatus } from '@/lib/api/types'
import { formatBytes } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Popover, PopoverPopup, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { ScrollArea } from '@/components/ui/scroll-area'
import { CloudQueue, DIRECTION_ICON } from '@/features/cloud/CloudQueue'
import { cn } from '@/lib/utils'

/** How the queue stands, as the title bar draws it. */
type CloudState = 'paused' | 'stalled' | 'failed' | 'going' | 'idle'

/** What the title bar draws of the queue: held still first, then that
 *  nothing can carry a file, then what failed, then what goes, else
 *  nothing to do. */
function cloudState(status: CloudStatus): CloudState {
  if (status.paused) return 'paused'
  if (status.stalled !== undefined) return 'stalled'
  if (status.failed > 0) return 'failed'
  if (status.waiting > 0) return 'going'
  return 'idle'
}

/**
 * The open space's cloud in the title bar (v0.261, ADR 0156): everything
 * there, how many files are on their way, what failed, or that the queue
 * is held still - the queue itself one press away, under the button, with
 * the way to hold it, go on, try again or call it all off.
 *
 * Drawn only for a space that keeps its files in a cloud. It reads the
 * queue counted, not the queue: a space sending its first year has
 * thousands of transfers, and the bar is drawn on every screen.
 */
export function CloudIndicator() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const cloud = useProfile().config.files?.cloud
  const placed =
    cloud?.plugin !== undefined && cloud.plugin !== '' && cloud.folder.replaceAll('/', '') !== ''
  const [open, setOpen] = useState(false)
  const status = useQuery({ ...queries.cloudStatus(), enabled: placed }).data
  if (!placed || status === undefined || !status.placed) return null

  const state = cloudState(status)
  const said = stateInWords(status, state, t)
  const labelled = t('cloudBar.labelled', { state: said })
  const Icon =
    state === 'stalled'
      ? CloudOff
      : state === 'failed'
        ? CloudExclamationPoint
        : state === 'going'
          ? status.running === undefined
            ? Cloud
            : DIRECTION_ICON[status.running.direction]
          : state === 'idle' && status.all_there
            ? CloudCheck
            : Cloud
  // Past two digits a badge says "99+": "99" for 101 failures is a count
  // that is wrong, not one that is short.
  const capped = (count: number) => (count > 99 ? '99+' : String(count))
  const badge =
    state === 'going'
      ? capped(status.waiting)
      : state === 'failed'
        ? capped(status.failed)
        : undefined

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="icon"
            size="icon-sm"
            className="relative"
            title={labelled}
            aria-label={labelled}
            data-state-of-cloud={state}
          />
        }
      >
        <Icon
          aria-hidden
          className={cn((state === 'failed' || state === 'stalled') && 'text-bad')}
        />
        {state === 'paused' && (
          <span
            aria-hidden
            className="absolute -right-0.5 -top-0.5 flex size-3.5 items-center justify-center rounded-full bg-warn text-on-warn"
          >
            <Pause className="size-2.5" />
          </span>
        )}
        {badge !== undefined && (
          <span
            aria-hidden
            className={cn(
              'absolute -right-1 -top-0.5 min-w-3.5 rounded-full px-1',
              'text-center font-mono text-2xs leading-3.5',
              state === 'failed' ? 'bg-bad text-on-bad' : 'bg-accent text-on-accent',
            )}
          >
            {badge}
          </span>
        )}
      </PopoverTrigger>
      <PopoverPopup align="end" arrow={false} size="lg" className="p-0">
        <header className="flex flex-col gap-0.5 border-b border-line px-3 py-2">
          <PopoverTitle render={<h3 />}>{t('cloudBar.title')}</PopoverTitle>
          <p className="text-xs text-dim first-letter:uppercase">{said}</p>
        </header>
        <ScrollArea
          render={<div />}
          orientation="vertical"
          className="max-h-96"
          viewportClassName="overscroll-contain"
          contentClassName="px-3 py-2"
        >
          <CloudQueue listed={8} />
        </ScrollArea>
        <footer className="flex gap-1 border-t border-line p-2">
          <Button
            variant="ghost"
            size="sm"
            className="flex-1"
            onClick={() => {
              setOpen(false)
              void navigate('/cloud')
            }}
          >
            {t('cloudOutside.open')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="flex-1"
            onClick={() => {
              setOpen(false)
              void navigate('/settings/files')
            }}
          >
            {t('cloudBar.settings')}
          </Button>
        </footer>
      </PopoverPopup>
    </Popover>
  )
}

/** The queue's state in a few words: the panel's first line, and after
 *  "Cloud:" the button's name. */
function stateInWords(status: CloudStatus, state: CloudState, t: TFunction): string {
  const size = formatBytes(status.bytes)
  switch (state) {
    case 'paused':
      return status.waiting > 0
        ? t('cloudBar.pausedWaiting', { count: status.waiting, size })
        : t('cloudBar.paused')
    case 'stalled':
      return t('cloudBar.stalled', { count: status.waiting })
    case 'failed':
      return status.waiting > 0
        ? t('cloudBar.failedWaiting', { count: status.failed, waiting: status.waiting })
        : t('cloudBar.failed', { count: status.failed })
    case 'going':
      return t('cloudBar.going', { count: status.waiting, size })
    case 'idle':
      return status.all_there ? t('cloudBar.allThere') : t('cloudBar.nothingWaits')
  }
}
