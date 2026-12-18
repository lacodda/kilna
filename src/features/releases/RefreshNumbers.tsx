import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { RefreshCw } from 'lucide-react'
import { refreshNumbers } from '@/lib/api/publish'
import type { NumbersRead } from '@/lib/api/types'
import { humanError } from '@/lib/errors'
import type { Publisher } from '@/lib/publishers'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'

interface Props {
  publisher: Publisher
  /** One release alone; every release out through the plugin when absent. */
  release?: { id: string; title: string }
  onClose: () => void
}

/**
 * The numbers of the space's releases, read by the plugin their door goes
 * out through (v0.227, ADR 0126): views, likes and comments, and - where
 * the platform's own analytics answer - watch time and subscribers. A number
 * belongs to its release by the release's own link, so what was read is
 * kept at once, beside the readings before it, and one undo takes it back.
 * Nothing is read until the person says so: a reading spends of the
 * platform's allowance.
 */
export function RefreshNumbers({ publisher, release, onClose }: Props) {
  const { t } = useTranslation()
  const { service, executable } = publisher
  const { running, follow, stop } = usePluginRun()
  const [read, setRead] = useState<NumbersRead | null>(null)
  const [failure, setFailure] = useState<unknown>(null)

  const go = useAppMutation({
    mutationFn: () => {
      setFailure(null)
      return follow((run) => refreshNumbers(executable, release?.id ?? null, run))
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
      title={t('publish.numbers.title', { service })}
      description={
        release === undefined
          ? t('publish.numbers.body', { service })
          : t('publish.numbers.bodyOne', { service, title: release.title })
      }
      // Wide enough for the plugin's own line: "12 of 36" read so far.
      size="lg"
      dismiss={running !== null ? 'none' : done ? 'close' : 'cancel'}
      footer={
        !done && (
          <Button variant="primary" disabled={go.isPending} onClick={() => go.mutate()}>
            <RefreshCw aria-hidden />
            {t('publish.numbers.go')}
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        {running !== null && (
          <div className="flex items-center gap-2">
            <RunBar
              running={running}
              label={t('publish.numbers.reading', { service })}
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
                : t('publish.numbers.kept', { n: read.kept, of: read.releases })}
            </p>
            {read.message != null && read.message.trim() !== '' && (
              <p className="text-dim">{read.message}</p>
            )}
            {read.left.length > 0 && (
              <details className="flex flex-col gap-1">
                <summary className="cursor-pointer text-dim">
                  {t('publish.numbers.left', { count: read.left.length })}
                </summary>
                <ul className="mt-1 flex max-h-[30vh] flex-col gap-1 overflow-y-auto">
                  {read.left.map((one, index) => (
                    <li key={`${one.release ?? one.url ?? ''}-${index}`} className="text-xs">
                      <b className="font-semibold text-text">{one.title}</b>
                      <span className="text-dim">{` · ${one.why}`}</span>
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </>
        )}
      </div>
    </Dialog>
  )
}
