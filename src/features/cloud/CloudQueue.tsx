import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import {
  CloudDownload,
  CloudOff,
  CloudSync,
  CloudUpload,
  Pause,
  Play,
  RotateCcw,
  X,
} from 'lucide-react'
import { cloudCancel, cloudCancelAll, cloudPause, cloudRetry, cloudTryNow } from '@/lib/api/cloud'
import type { Transfer } from '@/lib/api/types'
import { humanError, sayReason } from '@/lib/errors'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { ConfirmAction } from '@/components/ConfirmAction'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'

/** How many transfers the queue lists before it counts the rest. */
const LISTED = 20

/**
 * What goes to the cloud and comes back, in the order it goes: the file in
 * hand and how far along, what waits, what failed and why. It survives a
 * restart - the queue is the space's - and goes on by itself, unless it is
 * held still (v0.261). Drawn in Settings - Files and under the title bar's
 * cloud alike.
 */
export function CloudQueue({ listed = LISTED }: { listed?: number }) {
  const { t } = useTranslation()
  const transfers = useQuery(queries.cloudTransfers()).data ?? []
  const status = useQuery(queries.cloudStatus()).data
  const paused = status?.paused ?? false
  const [ending, setEnding] = useState(false)
  const stop = useAppMutation({
    mutationFn: cloudCancel,
    failure: 'cloud.cancelFailed',
    refresh: [keys.cloudTransfers],
  })
  const retry = useAppMutation({
    mutationFn: cloudRetry,
    failure: 'cloud.retryFailed',
    refresh: [keys.cloudTransfers],
  })
  const hold = useAppMutation({
    mutationFn: cloudPause,
    failure: 'cloud.pauseFailed',
    refresh: [keys.cloudTransfers],
  })
  const tryNow = useAppMutation({
    mutationFn: cloudTryNow,
    failure: 'cloud.retryFailed',
    refresh: [keys.cloudTransfers],
  })
  const end = useAppMutation({
    mutationFn: cloudCancelAll,
    failure: 'cloud.cancelFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (count) => {
      setEnding(false)
      say.ok(t('cloudSettings.cancelledAll', { count }))
    },
  })

  const failed = transfers.filter((one) => one.state === 'failed').length
  const waiting = transfers.filter((one) => one.state !== 'failed')
  const bytes = waiting.reduce((sum, one) => sum + one.size, 0)
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-2 text-xs">
        <span className="text-text">
          {transfers.length === 0
            ? t('cloudSettings.queueEmpty')
            : t('cloudSettings.queue', { count: waiting.length, size: formatBytes(bytes) })}
        </span>
        {paused && <span className="text-warn">{t('cloudSettings.paused')}</span>}
        <span className="ml-auto flex flex-wrap items-center gap-1">
          {(paused || transfers.length > 0) && (
            <Button
              size="xs"
              variant="ghost"
              disabled={hold.isPending}
              onClick={() => hold.mutate(!paused)}
            >
              {paused ? <Play aria-hidden /> : <Pause aria-hidden />}
              {paused ? t('cloudSettings.goOn') : t('cloudSettings.pause')}
            </Button>
          )}
          {failed > 0 && (
            <Button
              size="xs"
              variant="ghost"
              disabled={retry.isPending}
              onClick={() => retry.mutate()}
            >
              <RotateCcw aria-hidden />
              {t('cloudSettings.retry', { count: failed })}
            </Button>
          )}
          {transfers.length > 0 && (
            <Button size="xs" variant="ghost" onClick={() => setEnding(true)}>
              <X aria-hidden />
              {t('cloudSettings.cancelAll')}
            </Button>
          )}
        </span>
      </div>
      {status?.stalled !== undefined && !paused && (
        // Nothing can carry a file: said once, here, rather than as a
        // failure on every file of the queue (v0.261).
        <div
          role="status"
          className="flex items-start gap-2 rounded-md border border-bad/40 px-2 py-1.5 text-xs"
        >
          <CloudOff aria-hidden className="mt-0.5 size-3.5 shrink-0 text-bad" />
          <span className="flex flex-col gap-0.5">
            <span className="text-bad">{sayReason(status.stalled)}</span>
            <span className="text-faint">{t('cloudSettings.stalledHint')}</span>
          </span>
          <Button
            size="xs"
            variant="ghost"
            className="ml-auto shrink-0"
            disabled={tryNow.isPending}
            onClick={() => tryNow.mutate()}
          >
            <RotateCcw aria-hidden />
            {t('cloudSettings.tryNow')}
          </Button>
        </div>
      )}
      {transfers.length > 0 && (
        <ul className="flex flex-col gap-1" aria-label={t('cloudSettings.queueLabel')}>
          {transfers.slice(0, listed).map((transfer) => (
            <TransferLine
              key={transfer.id}
              transfer={transfer}
              onStop={() => stop.mutate(transfer.id)}
            />
          ))}
        </ul>
      )}
      {transfers.length > listed && (
        <p className="text-xs text-faint">
          {t('cloudSettings.more', { count: transfers.length - listed })}
        </p>
      )}
      <ConfirmAction
        open={ending}
        onOpenChange={setEnding}
        title={t('cloudSettings.cancelAllTitle', { count: transfers.length })}
        description={
          status?.send_new === true
            ? t('cloudSettings.cancelAllBodySending')
            : t('cloudSettings.cancelAllBody')
        }
        actionLabel={t('cloudSettings.cancelAll')}
        pending={end.isPending}
        onConfirm={() => end.mutate()}
      />
    </div>
  )
}

/** What stopping a transfer says it does, by which way it goes. */
const STOP = {
  up: 'cloud.menu.stopUp',
  down: 'cloud.menu.stopDown',
  move: 'cloud.menu.stopMove',
  // A replacement called off sends nothing, and the copy it was to replace
  // stays where it is (v0.260).
  replace: 'cloud.menu.stopUp',
} as const

/** The icon of a transfer, by which way it goes. */
export const DIRECTION_ICON = {
  up: CloudUpload,
  down: CloudDownload,
  move: CloudSync,
  replace: CloudUpload,
} as const

function TransferLine({ transfer, onStop }: { transfer: Transfer; onStop: () => void }) {
  const { t } = useTranslation()
  const name = transfer.written.slice(transfer.written.lastIndexOf('/') + 1)
  const Icon = DIRECTION_ICON[transfer.direction]
  // A move says where its copy comes from, as well as where it goes (v0.257);
  // a replacement, the copy it takes the place of (v0.260).
  const steps =
    transfer.moved_from === undefined
      ? transfer.written
      : `${transfer.moved_from} → ${transfer.written}`
  return (
    <li className="flex min-w-0 flex-col gap-1 rounded-md border border-line px-2 py-1.5 text-xs">
      <span className="flex min-w-0 items-center gap-2">
        <Icon aria-hidden className="size-3.5 shrink-0 text-faint" />
        <span className="min-w-0 truncate font-mono" title={steps}>
          {name}
        </span>
        <span className="shrink-0 text-faint">
          {t(`cloudSettings.state.${transfer.state}`)}
          {transfer.free && ` · ${t('cloudSettings.freeing')}`}
        </span>
        <span className="ml-auto shrink-0 font-mono text-faint tabular-nums">
          {formatBytes(transfer.size)}
        </span>
        {/* A move under way is a moment's work, and is not stopped. */}
        {!(transfer.direction === 'move' && transfer.state === 'running') && (
          <Button
            size="icon-xs"
            variant="icon"
            title={t(STOP[transfer.direction])}
            aria-label={t(STOP[transfer.direction])}
            onClick={onStop}
          >
            <X aria-hidden />
          </Button>
        )}
      </span>
      {transfer.state === 'running' && (
        <Progress
          size="sm"
          label={t('cloudSettings.progress', { name })}
          value={transfer.share === undefined ? null : transfer.share * 100}
        />
      )}
      {transfer.state === 'failed' && (
        <span className="text-bad">{humanError(transfer.error)}</span>
      )}
    </li>
  )
}
