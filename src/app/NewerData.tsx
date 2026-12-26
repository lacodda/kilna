import { useEffect, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useMutation } from '@tanstack/react-query'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Lock } from 'lucide-react'
import { goBackToCopies, onUpdateProgress, takeNewerKilna } from '@/lib/api/diagnostics'
import type { StartRefusal } from '@/lib/api/types'
import { humanError } from '@/lib/errors'
import { formatDayWhole } from '@/lib/format'
import { openExternal } from '@/lib/link'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { ProductMark } from '@/components/ui/product-mark'
import { Progress } from '@/components/ui/progress'
import { ResizeEdges, TitleBar } from '@/components/ui/window-frame'

const RELEASES = 'https://github.com/lacodda/kilna/releases'

/**
 * The window of a kilna that finds data of a newer one (v2.0, ADR 0309): what
 * happened, and what can be done about it. It stands in place of the whole
 * application - there is no space behind it, so nothing here asks for one.
 */
export function NewerData({ refusal }: { refusal: StartRefusal }) {
  const { t } = useTranslation()
  const { openedBy, early, space, copiedAt, installs } = refusal
  const [share, setShare] = useState(0)

  // Whatever was painted before the page is taken down here, as the
  // application's own splash does it.
  useEffect(() => {
    document.getElementById('splash')?.remove()
    const listening = onUpdateProgress(setShare)
    return () => {
      void listening.then((stop) => stop()).catch(() => undefined)
    }
  }, [])

  const take = useMutation({ mutationFn: () => takeNewerKilna(early) })
  const back = useMutation({ mutationFn: goBackToCopies })
  // Either ends this kilna when it is done, so what is pressed stays pressed.
  const busy = take.isPending || take.isSuccess || back.isPending || back.isSuccess
  const taking = take.isPending || take.isSuccess

  return (
    <div className="flex h-full flex-col">
      <TitleBar
        mark={<ProductMark product="kilna" size={20} />}
        labels={{
          minimize: t('shell.minimize'),
          maximize: t('shell.maximize'),
          restore: t('shell.restore'),
          close: t('shell.close'),
        }}
      >
        <div className="flex items-center gap-2">
          <b className="text-base font-semibold">{t('app.name')}</b>
          <small className="font-mono text-2xs text-faint">{__APP_VERSION__}</small>
        </div>
      </TitleBar>
      <main className="flex min-h-0 flex-1 overflow-y-auto px-6 py-8">
        <div className="m-auto flex w-full max-w-160 flex-col gap-5">
          <div className="flex flex-col gap-2.5">
            <Lock aria-hidden className="size-8 text-warn" strokeWidth={1.75} />
            <h1 className="text-2xl font-semibold">
              {openedBy === null ? (
                t('outside.refusal.newerTitle')
              ) : (
                <>
                  {t('newerData.title')} <span className="font-mono">{openedBy}</span>
                </>
              )}
            </h1>
            <p className="text-lg">{t('newerData.older', { version: __APP_VERSION__ })}</p>
            <p className="text-dim">
              {t(early ? 'newerData.byAlpha' : 'newerData.byNewer')}
              {space !== null && ` ${t('newerData.space', { space })}`}
            </p>
          </div>

          <Panel className="overflow-hidden rounded-lg bg-raise p-0">
            <Way
              title={t(early ? 'newerData.toAlpha' : 'newerData.toNewer')}
              hint={t(early ? 'newerData.toAlphaHint' : 'newerData.toNewerHint')}
              failed={take.isError && t('newerData.takeFailed', { cause: humanError(take.error) })}
              under={taking && <Progress value={share * 100} label={t('newerData.taking')} />}
            >
              {installs ? (
                <Button
                  variant="primary"
                  disabled={busy}
                  onClick={() => {
                    setShare(0)
                    take.mutate()
                  }}
                >
                  {taking
                    ? t('newerData.taking')
                    : t(early ? 'newerData.takeAlpha' : 'newerData.takeNewer')}
                </Button>
              ) : (
                <Button
                  variant="primary"
                  disabled={busy}
                  onClick={() => void openExternal(RELEASES)}
                >
                  {t('outside.refusal.releases')}
                </Button>
              )}
            </Way>
            {copiedAt !== null && (
              <Way
                title={t('newerData.stay')}
                hint={t('newerData.stayHint')}
                failed={back.isError && humanError(back.error)}
              >
                <Button disabled={busy} onClick={() => back.mutate()}>
                  {back.isPending || back.isSuccess
                    ? t('newerData.openingCopy')
                    : t('newerData.openCopy', { day: formatDayWhole(copiedAt) })}
                </Button>
              </Way>
            )}
            <Way title={t('newerData.nothing')} hint={t('newerData.nothingHint')}>
              <Button disabled={busy} onClick={() => void getCurrentWindow().close()}>
                {t('outside.refusal.close')}
              </Button>
            </Way>
          </Panel>
        </div>
      </main>
      <ResizeEdges />
    </div>
  )
}

/** One way out: what it is, what comes of it, and its button. */
function Way({
  title,
  hint,
  failed = false,
  under = false,
  children,
}: {
  title: string
  hint: string
  /** Why it did not work, said where it was pressed. */
  failed?: string | false
  under?: ReactNode
  children: ReactNode
}) {
  return (
    <section
      aria-label={title}
      className="flex flex-wrap items-center gap-x-4 gap-y-3 border-t border-line px-4 py-3.5 first:border-t-0"
    >
      <div className="min-w-0 flex-[1_1_300px]">
        <h2 className="text-base font-semibold">{title}</h2>
        <p className="text-sm text-dim">{hint}</p>
      </div>
      {children}
      {under && <div className="basis-full">{under}</div>}
      {failed !== false && (
        <p role="alert" className="basis-full text-sm text-bad">
          {failed}
        </p>
      )}
    </section>
  )
}
