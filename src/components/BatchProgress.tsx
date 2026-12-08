import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Batch } from '@/lib/api/types'
import { remaining, tally } from '@/lib/batches'
import { formatAbout } from '@/lib/format'
import { inLanguage } from '@/lib/pluginWords'
import { queries } from '@/lib/query/queries'
import { useNow } from '@/lib/useNow'
import { labelOf, useProfile } from '@/lib/useProfile'
import { Progress } from '@/components/ui/progress'

/**
 * What a batch is called (v0.178): the profile's action, or the plugin's
 * command, in the window's language - the words of the button it was asked
 * by.
 */
export function useBatchLabel(batch: Batch): string {
  const { i18n } = useTranslation()
  const profile = useProfile()
  const plugins = useQuery({ ...queries.plugins(), enabled: batch.of.kind === 'plugin' })
  if (batch.of.kind === 'action') return labelOf(profile.config.prompts, batch.of.action)
  const { executable, command } = batch.of
  const found = (plugins.data ?? [])
    .find((plugin) => plugin.executable === executable)
    ?.manifest?.commands.find((one) => one.key === command)
  return found === undefined ? command : inLanguage(i18n.language, found.label, found.labels)
}

/**
 * One batch as far as it is (v0.178): what it is, "2 of 5", what failed,
 * about how long the rest will take, and a bar that fills.
 *
 * The bar fills because a batch knows how many of its items have ended -
 * counted, not invented. How long the rest will take is reckoned from the
 * pace so far and said rounded, and not before one item has ended.
 */
export function BatchProgress({
  batch,
  name,
  head,
  className,
}: {
  batch: Batch
  /** What the batch is called: said to a screen reader with the bar, and
   *  drawn unless `head` stands for it. */
  name: string
  /** What is drawn for the name instead: a link to where it went. */
  head?: ReactNode
  className?: string
}) {
  const { t } = useTranslation()
  const now = useNow(5000)
  const counts = tally(batch)
  const left = remaining(batch, now)
  const about = left === null ? null : formatAbout(left)
  const said = [
    t('batch.of', { ended: counts.ended, total: counts.total }),
    counts.failed > 0 ? t('batch.failed', { count: counts.failed }) : null,
    about === null ? null : t('batch.about', { time: about }),
  ]
    .filter((part) => part !== null)
    .join(' · ')

  return (
    <div className={className ?? 'flex min-w-0 flex-col gap-1.5'}>
      <span className="flex min-w-0 items-baseline gap-2">
        <span className="min-w-0 flex-1 truncate text-sm font-semibold">{head ?? name}</span>
        <span className="shrink-0 text-xs text-dim tabular-nums">{said}</span>
      </span>
      <Progress
        size="sm"
        tone={counts.failed > 0 ? 'bad' : 'warn'}
        value={counts.ended}
        max={Math.max(counts.total, 1)}
        label={t('batch.progressOf', { label: name })}
      />
    </div>
  )
}
