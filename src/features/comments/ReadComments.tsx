import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Download } from 'lucide-react'
import { readComments } from '@/lib/api/comments'
import type { CommentsRead } from '@/lib/api/types'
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
  onClose: () => void
}

/**
 * What the audience wrote under the channel's videos, read by the plugin the
 * releases go out through (v0.228, ADR 0127). A thread is tied to its
 * comment by the platform's own id, so what was read is kept at once - new
 * comments, answers the channel gave there, words changed there - and one
 * undo takes it back. The background reads the same by the clock (v1.14);
 * this is the read somebody will not wait for.
 */
export function ReadComments({ publisher, onClose }: Props) {
  const { t } = useTranslation()
  const { service, executable } = publisher
  const { running, follow, stop } = usePluginRun()
  const [read, setRead] = useState<CommentsRead | null>(null)
  const [failure, setFailure] = useState<unknown>(null)

  const go = useAppMutation({
    mutationFn: () => {
      setFailure(null)
      return follow((run) => readComments(executable, run))
    },
    refresh: [...refresh.comment, keys.pluginQuotas],
    onSuccess: setRead,
    onError: setFailure,
  })

  const done = read !== null
  const changed = read !== null && read.new + read.answered + read.edited + read.linked > 0
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && running === null) onClose()
      }}
      title={t('comments.platform.title', { service })}
      description={t('comments.platform.body', { service })}
      // Wide enough for the plugin's own line: "120 of 400" read so far.
      size="lg"
      dismiss={running !== null ? 'none' : done ? 'close' : 'cancel'}
      footer={
        !done && (
          <Button variant="primary" disabled={go.isPending} onClick={() => go.mutate()}>
            <Download aria-hidden />
            {t('comments.platform.go')}
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        {running !== null && (
          <div className="flex items-center gap-2">
            <RunBar
              running={running}
              label={t('comments.platform.reading', { service })}
              onStop={stop}
            />
          </div>
        )}
        {failure !== null && <p className="text-warn">{humanError(failure)}</p>}
        {read !== null && (
          <>
            {changed ? (
              <p>
                {[
                  read.new > 0 && t('comments.platform.new', { count: read.new }),
                  read.answered > 0 && t('comments.platform.answered', { count: read.answered }),
                  read.edited > 0 && t('comments.platform.edited', { count: read.edited }),
                  read.linked > 0 && t('comments.platform.linked', { count: read.linked }),
                ]
                  .filter(Boolean)
                  .join(' ')}
              </p>
            ) : (
              <p>{t('comments.platform.nothingNew')}</p>
            )}
            {read.message != null && read.message.trim() !== '' && (
              <p className="text-dim">{read.message}</p>
            )}
            {read.left.length > 0 && (
              <details className="flex flex-col gap-1">
                <summary className="cursor-pointer text-dim">
                  {t('comments.platform.left', { count: read.left.length })}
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
