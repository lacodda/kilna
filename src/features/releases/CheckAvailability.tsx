import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Eye } from 'lucide-react'
import { checkAvailability } from '@/lib/api/publish'
import type { AvailabilityRead } from '@/lib/api/types'
import { humanError } from '@/lib/errors'
import type { Publisher } from '@/lib/publishers'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { AvailabilityChanges } from '@/features/releases/AvailabilityChanges'
import { PlatformLeft } from '@/features/releases/PlatformLeft'
import { RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'

interface Props {
  publisher: Publisher
  onClose: () => void
}

/**
 * Who can still see the space's releases, read by the plugin they went out
 * through (v0.249, ADR 0144): what was closed, opened or deleted on the
 * platform since it was last read is kept here at once, and one undo takes
 * it back. Nothing is changed there.
 */
export function CheckAvailability({ publisher, onClose }: Props) {
  const { t } = useTranslation()
  const { service, executable } = publisher
  const { running, follow, stop } = usePluginRun()
  const [read, setRead] = useState<AvailabilityRead | null>(null)
  const [failure, setFailure] = useState<unknown>(null)

  const go = useAppMutation({
    mutationFn: () => {
      setFailure(null)
      return follow((run) => checkAvailability(executable, null, run))
    },
    refresh: [...refresh.release, keys.pluginQuotas],
    onSuccess: setRead,
    onError: setFailure,
  })

  const done = read !== null
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && running === null) onClose()
      }}
      title={t('availability.check.title', { service })}
      description={t('availability.check.body', { service })}
      size="lg"
      dismiss={running !== null ? 'none' : done ? 'close' : 'cancel'}
      footer={
        !done && (
          <Button variant="primary" disabled={go.isPending} onClick={() => go.mutate()}>
            <Eye aria-hidden />
            {t('availability.check.go')}
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        {running !== null && (
          <div className="flex items-center gap-2">
            <RunBar
              running={running}
              label={t('availability.check.reading', { service })}
              onStop={stop}
            />
          </div>
        )}
        {failure !== null && <p className="text-warn">{humanError(failure)}</p>}
        {read !== null && (
          <>
            <p>
              {read.releases === 0
                ? t('publish.numbers.nothing', { service })
                : t('availability.check.read', { n: read.read, of: read.releases })}{' '}
              {read.read > 0 && t('availability.check.changed', { count: read.changed.length })}
            </p>
            <AvailabilityChanges changed={read.changed} />
            {read.message != null && read.message.trim() !== '' && (
              <p className="text-dim">{read.message}</p>
            )}
            <PlatformLeft left={read.left} />
          </>
        )}
      </div>
    </Dialog>
  )
}
