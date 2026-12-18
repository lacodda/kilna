import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { PluginMonthQuota } from '@/lib/api/types'
import { formatNumber } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { cn } from '@/lib/utils'
import { Progress } from '@/components/ui/progress'

/** How full a month's allowance is, as a tone: past what it allows is bad,
 *  the last fifth a warning. */
function toneOf(used: number, limit: number): 'good' | 'warn' | 'bad' {
  if (used >= limit) return 'bad'
  return used >= limit * 0.8 ? 'warn' : 'good'
}

/** What a plugin's service was spent this month, said one way wherever it is
 *  said: against what the service allows when that is known - `12 / 60` -
 *  or with what it said is left. */
export function sayQuota(spent: PluginMonthQuota, t: TFunction): string {
  const used = formatNumber(spent.used, 0)
  if (spent.limit !== null)
    return t('plugins.monthQuotaOf', {
      used,
      limit: formatNumber(spent.limit, 0),
      unit: spent.unit,
    })
  if (spent.left !== null)
    return t('plugins.monthQuotaLeft', {
      used,
      left: formatNumber(spent.left, 0),
      unit: spent.unit,
    })
  return t('plugins.monthQuota', { used, unit: spent.unit })
}

/** A plugin as the counters name it: its executable without the prefix every
 *  plugin's name carries. */
function shortName(executable: string): string {
  return executable.replace(/^kilna-plugin-/, '')
}

/** One plugin's month: its name, what was spent, and a bar that fills
 *  against the allowance when there is one. */
function QuotaLine({ executable, spent }: { executable: string; spent: PluginMonthQuota }) {
  const { t } = useTranslation()
  const said = sayQuota(spent, t)
  return (
    <li className="flex min-w-0 flex-col gap-1">
      <span className="flex min-w-0 items-baseline gap-2 text-sm">
        <span className="min-w-0 truncate font-semibold" title={executable}>
          {shortName(executable)}
        </span>
        <span className="ml-auto shrink-0 text-xs text-dim tabular-nums">{said}</span>
      </span>
      {spent.limit !== null && spent.limit > 0 && (
        <Progress
          size="sm"
          tone={toneOf(spent.used, spent.limit)}
          value={Math.min(spent.used, spent.limit)}
          max={spent.limit}
          label={t('plugins.monthQuotaOfName', { name: shortName(executable), said })}
        />
      )}
    </li>
  )
}

/**
 * What each plugin's service was spent this month (v0.178, FR-21 21.1): a
 * generator's downloads against the `60` a month its plan allows, beside the
 * work that spends them - on the dashboard and on a collection, not only in
 * Settings and in the toast a run ends with. Nothing is drawn while no
 * plugin has said what it spends.
 */
export function PluginQuotas({ className }: { className?: string }) {
  const quotas = useQuery(queries.pluginQuotas())
  // A line per unit a plugin spends in (v0.231): Suno's songs in credits,
  // its downloads in downloads.
  const entries = Object.entries(quotas.data ?? {}).flatMap(([executable, units]) =>
    units.map((spent) => ({ executable, spent })),
  )
  if (entries.length === 0) return null
  return (
    <ul className={cn('flex flex-col gap-2', className)}>
      {entries.map(({ executable, spent }) => (
        <QuotaLine key={`${executable}:${spent.unit}`} executable={executable} spent={spent} />
      ))}
    </ul>
  )
}

/** Whether any plugin has a month to say: what decides that a counter's
 *  frame is drawn at all. */
export function useHasQuotas(): boolean {
  const quotas = useQuery(queries.pluginQuotas())
  return Object.values(quotas.data ?? {}).some((units) => units.length > 0)
}
