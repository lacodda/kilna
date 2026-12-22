import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Check, ChevronDown, Clock, LoaderCircle, Minus, Plug, X } from 'lucide-react'
import type { BatchItem, ItemState, Plugin, PluginBatchReport } from '@/lib/api/types'
import { cancelPlugin, runPluginBatch } from '@/lib/api/plugins'
import { sayReason } from '@/lib/errors'
import { inLanguage } from '@/lib/pluginWords'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { cn } from '@/lib/utils'
import { BatchProgress } from '@/components/BatchProgress'
import { Dialog } from '@/components/AppDialog'
import { ActionBarButton } from '@/components/ui/action-bar'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'
import { Progress } from '@/components/ui/progress'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

interface Props {
  /** The works ticked right now - or a collection's works. */
  workIds: readonly string[]
  /** Drawn as a bar's button (the catalogue's) or a plain one. */
  inBar?: boolean
}

interface Chosen {
  plugin: Plugin
  command: string
  label: string
}

/**
 * A plugin's batch command over many works at once (v0.155, FR-21 21.3): a
 * render by a preset for every track ticked, or every work of a collection.
 * The command is chosen, then how many run at a time - one to four - and the
 * batch shows how far it is, stops on a press, and says work by work how it
 * ended.
 *
 * While it runs, every work has its line (v0.178): waiting, running with
 * what the plugin last wrote about it, done or failed - read off the batch
 * the backend follows, which "Running now" counts as well. Until then the
 * dialog had a count, and the plugin's own lines were dropped.
 */
export function BulkPlugins({ workIds, inBar = true }: Props) {
  const { t, i18n } = useTranslation()
  const plugins = useQuery(queries.plugins())
  const [chosen, setChosen] = useState<Chosen | null>(null)
  const [parallel, setParallel] = useState('2')
  const [report, setReport] = useState<PluginBatchReport | null>(null)
  // The batch going, by the id this dialog gave it.
  const [batchId, setBatchId] = useState<string | null>(null)
  const batches = useQuery({ ...queries.batches(), staleTime: 0, enabled: batchId !== null })
  const live = batches.data?.find((one) => one.id === batchId)

  const run = useAppMutation({
    mutationFn: (one: Chosen) => {
      const id = crypto.randomUUID()
      setBatchId(id)
      return runPluginBatch(one.plugin.executable, one.command, workIds, Number(parallel), id)
    },
    failure: 'plugins.batchFailed',
    // What the runs spent of their service is counted as they come back.
    refresh: [...refresh.works, keys.pluginQuotas],
    onSuccess: (done) => setReport(done),
  })

  const commands = (plugins.data ?? []).flatMap((plugin) =>
    plugin.usable && plugin.enabled && plugin.manifest !== null
      ? plugin.manifest.commands
          .filter((command) => command.batch === true && command.target === 'work')
          .map((command) => ({
            plugin,
            command: command.key,
            label: inLanguage(i18n.language, command.label, command.labels),
          }))
      : [],
  )
  if (commands.length === 0 || workIds.length === 0) return null

  const trigger = inBar ? (
    <ActionBarButton render={<MenuTrigger render={<Button size="sm" variant="ghost" />} />}>
      {t('plugins.batchMenu')}
      <ChevronDown aria-hidden />
    </ActionBarButton>
  ) : (
    <MenuTrigger render={<Button size="sm" variant="ghost" />}>
      {t('plugins.batchMenu')}
      <ChevronDown aria-hidden />
    </MenuTrigger>
  )

  return (
    <>
      <Menu>
        {trigger}
        <MenuPopup align="start" side="top">
          {commands.map((one) => (
            <MenuAction
              icon={Plug}
              key={`${one.plugin.executable}:${one.command}`}
              onClick={() => setChosen(one)}
            >
              {one.label}
            </MenuAction>
          ))}
        </MenuPopup>
      </Menu>

      {chosen !== null && (
        <Dialog
          open
          onOpenChange={(open) => {
            if (!open && !run.isPending) {
              setChosen(null)
              setReport(null)
            }
          }}
          title={t('plugins.batchTitle', { label: chosen.label, count: workIds.length })}
          dismiss={report !== null ? 'close' : run.isPending ? 'none' : 'cancel'}
          footer={
            report === null ? (
              run.isPending ? (
                <Button
                  variant="danger"
                  disabled={batchId === null}
                  onClick={() => {
                    if (batchId !== null) void cancelPlugin(batchId)
                  }}
                >
                  {t('plugins.batchStop')}
                </Button>
              ) : (
                <Button variant="primary" onClick={() => run.mutate(chosen)}>
                  {t('plugins.batchRun', { count: workIds.length })}
                </Button>
              )
            ) : undefined
          }
        >
          {report === null ? (
            <div className="flex flex-col gap-3">
              <div className="flex items-center gap-2">
                <span className="text-sm text-dim">{t('plugins.batchParallel')}</span>
                <SegmentedControl
                  aria-label={t('plugins.batchParallel')}
                  value={parallel}
                  onValueChange={setParallel}
                >
                  {['1', '2', '3', '4'].map((one) => (
                    <Segment key={one} value={one} disabled={run.isPending}>
                      {one}
                    </Segment>
                  ))}
                </SegmentedControl>
              </div>
              {run.isPending &&
                (live === undefined ? (
                  <Progress size="sm" label={t('plugins.batchProgress')} />
                ) : (
                  <div className="flex flex-col gap-2">
                    <BatchProgress batch={live} name={chosen.label} />
                    <ul
                      aria-label={t('plugins.batchWorks')}
                      className="flex max-h-72 flex-col gap-1 overflow-y-auto"
                    >
                      {live.items.map((item) => (
                        <ItemLine key={item.key} item={item} />
                      ))}
                    </ul>
                  </div>
                ))}
            </div>
          ) : (
            <div className="flex flex-col gap-2">
              <p className="text-sm">
                {t(report.cancelled ? 'plugins.batchStopped' : 'plugins.batchFinished', {
                  ok: report.items.filter((one) => one.ok).length,
                  failed: report.items.filter((one) => !one.ok).length,
                })}
              </p>
              <ul className="flex flex-col gap-0.5 text-xs">
                {report.items.map((one) => (
                  <li key={one.id} className="flex gap-1.5">
                    <span className={one.ok ? 'text-good' : 'text-bad'}>{one.ok ? '✓' : '✕'}</span>
                    <span className="font-semibold">{one.title}</span>
                    {one.message !== null && <span className="text-dim">{one.message}</span>}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </Dialog>
      )}
    </>
  )
}

/** How an item stands, drawn: a mark with the word for a screen reader. */
const MARKS: Record<ItemState, { icon: typeof Check; className: string }> = {
  waiting: { icon: Clock, className: 'text-faint' },
  running: { icon: LoaderCircle, className: 'animate-spin text-warn' },
  done: { icon: Check, className: 'text-good' },
  failed: { icon: X, className: 'text-bad' },
  stopped: { icon: Minus, className: 'text-faint' },
}

/** One work of a batch going: where it stands, and what its run last said
 *  about it - or why it failed. */
function ItemLine({ item }: { item: BatchItem }) {
  const { t } = useTranslation()
  const mark = MARKS[item.state]
  const Icon = mark.icon
  const state = t(`batch.state.${item.state}`)
  const said = item.why !== null ? sayReason(item.why) : (item.line ?? state)
  return (
    <li className="flex min-w-0 items-center gap-2 text-xs">
      <Icon role="img" aria-label={state} className={cn('size-3.5 shrink-0', mark.className)} />
      <span className="max-w-[45%] shrink-0 truncate font-semibold">{item.title}</span>
      {item.state === 'running' && item.share !== null && (
        <Progress
          size="sm"
          className="w-16 shrink-0"
          value={item.share * 100}
          label={t('plugins.progress', { label: item.title })}
        />
      )}
      <span
        className={cn('min-w-0 flex-1 truncate', item.why !== null ? 'text-bad' : 'text-dim')}
        title={said}
      >
        {said}
      </span>
    </li>
  )
}
