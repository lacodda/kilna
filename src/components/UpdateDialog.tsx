import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useMutation, useQuery } from '@tanstack/react-query'
import { onUpdateProgress, updateKilna } from '@/lib/api/diagnostics'
import { humanError } from '@/lib/errors'
import { openExternal } from '@/lib/link'
import { queries } from '@/lib/query/queries'
import { Dialog } from '@/components/AppDialog'
import { Loaded } from '@/components/Loaded'
import { Markdown } from '@/components/Markdown'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'

/** Where a kilna that cannot replace itself is taken from. */
const RELEASES = 'https://github.com/lacodda/kilna/releases/latest'

/**
 * The newer kilna: what it brings, and the press that puts it in this one's
 * place (v1.28, ADR 0185). What is going on would end with the restart, so it
 * is said before the press rather than asked about after it.
 */
export function UpdateDialog({
  open,
  onOpenChange,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const { t } = useTranslation()
  const found = useQuery({ ...queries.newKilna(), enabled: open })
  const activity = useQuery({ ...queries.activity(), enabled: open }).data
  const going = (activity?.running ?? 0) + (activity?.queued ?? 0)
  const [share, setShare] = useState(0)

  useEffect(() => {
    if (!open) return
    const listening = onUpdateProgress(setShare)
    return () => {
      void listening.then((stop) => stop()).catch(() => undefined)
    }
  }, [open])

  const install = useMutation({
    mutationFn: () => {
      // What the window writes down as it closes is written now: the
      // installer does not wait for a page to say goodbye.
      window.dispatchEvent(new Event('pagehide'))
      return updateKilna()
    },
  })

  const update = found.data
  return (
    <Dialog
      open={open}
      // Shut while it comes down, it would only hide that kilna is about to
      // restart.
      onOpenChange={(next) => (next || !install.isPending) && onOpenChange(next)}
      size="lg"
      title={update ? t('update.title', { version: update.version }) : t('update.heading')}
      description={update?.installs === true ? t('update.how') : undefined}
      dismiss={install.isPending ? 'none' : update === null ? 'close' : 'cancel'}
      footer={
        update &&
        (update.installs ? (
          <Button
            variant="primary"
            disabled={install.isPending}
            onClick={() => {
              setShare(0)
              install.mutate()
            }}
          >
            {t(install.isPending ? 'update.updating' : 'update.install')}
          </Button>
        ) : (
          <Button variant="primary" onClick={() => void openExternal(RELEASES)}>
            {t('about.download', { version: update.version })}
          </Button>
        ))
      }
    >
      <Loaded query={found}>
        {(update) =>
          update === null ? (
            <p>{t('about.latest')}</p>
          ) : (
            <>
              {!update.installs && <p className="text-dim">{t('update.byHand')}</p>}
              {update.installs && going > 0 && (
                <p role="status" className="text-warn">
                  {t('update.going', { count: going })}
                </p>
              )}
              {install.isPending && <Progress value={share * 100} label={t('update.updating')} />}
              {/* Said here and not in passing: whoever pressed may have looked
                  away while it came down. */}
              {install.isError && (
                <p role="alert" className="text-bad">
                  {t('update.failed', { cause: humanError(install.error) })}
                </p>
              )}
              <Markdown body={update.notes} />
            </>
          )
        }
      </Loaded>
    </Dialog>
  )
}
