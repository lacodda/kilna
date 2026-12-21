import { useTranslation } from 'react-i18next'
import {
  Cloud,
  CloudCheck,
  CloudDownload,
  CloudExclamationPoint,
  CloudSync,
  CloudUpload,
  type LucideIcon,
} from 'lucide-react'
import type { CloudStanding, Transfer } from '@/lib/api/types'
import { humanError } from '@/lib/errors'
import { cn } from '@/lib/utils'

/**
 * How a file stands with the space's cloud (v0.193), as a mark on it: on
 * its way up or back and how far, failed to go and why, up, changed since
 * it went, or only there. Nothing for a file the cloud has never held.
 * The Files tab's tiles and the cloud's own folders (v0.262) draw the same.
 */
export function CloudMark({
  standing,
  transfer,
}: {
  standing?: CloudStanding
  transfer?: Transfer
}) {
  const { t } = useTranslation()
  const mark = ((): { Icon: LucideIcon; said: string; tone: string; share?: number } | null => {
    if (transfer?.direction === 'move') {
      // The file is here and the cloud holds it; only its copy there is on
      // its way to the same steps (v0.257).
      if (transfer.state === 'failed') {
        return {
          Icon: CloudExclamationPoint,
          said: t('cloud.mark.failedMove', { reason: humanError(transfer.error) }),
          tone: 'text-bad',
        }
      }
      const running = transfer.state === 'running'
      return {
        Icon: CloudSync,
        said: running ? t('cloud.mark.goingMove') : t('cloud.mark.waitingMove'),
        tone: running ? 'text-accent' : 'text-dim',
      }
    }
    if (transfer !== undefined) {
      const up = transfer.direction === 'up'
      if (transfer.state === 'failed') {
        return {
          Icon: CloudExclamationPoint,
          said: t(up ? 'cloud.mark.failedUp' : 'cloud.mark.failedDown', {
            reason: humanError(transfer.error),
          }),
          tone: 'text-bad',
        }
      }
      const running = transfer.state === 'running'
      return {
        Icon: up ? CloudUpload : CloudDownload,
        said: running
          ? t(up ? 'cloud.mark.goingUp' : 'cloud.mark.comingDown')
          : t(up ? 'cloud.mark.waitingUp' : 'cloud.mark.waitingDown'),
        tone: running ? 'text-accent' : 'text-dim',
        share: running ? transfer.share : undefined,
      }
    }
    if (standing === 'up') return { Icon: CloudCheck, said: t('cloud.mark.up'), tone: 'text-good' }
    if (standing === 'changed') {
      return { Icon: CloudSync, said: t('cloud.mark.changed'), tone: 'text-warn' }
    }
    if (standing === 'onlyThere') {
      return { Icon: Cloud, said: t('cloud.mark.onlyThere'), tone: 'text-dim' }
    }
    return null
  })()
  if (mark === null) return null
  const { Icon, said, tone, share } = mark
  return (
    <span
      role="img"
      aria-label={said}
      title={said}
      className={cn(
        'flex h-5 shrink-0 items-center gap-0.5 rounded-sm bg-raise/90 px-1 shadow-lift',
        tone,
      )}
    >
      <Icon aria-hidden className="size-3.5" />
      {share !== undefined && (
        <span className="font-mono text-2xs tabular-nums">{Math.round(share * 100)}%</span>
      )}
    </span>
  )
}
