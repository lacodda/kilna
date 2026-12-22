import { useTranslation } from 'react-i18next'
import type { ScheduledRelease } from '@/lib/api/types'
import { formatDay, formatNumber, formatShare } from '@/lib/format'
import { weekNumbers } from '@/lib/weekNumbers'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Widget } from '@/features/dashboard/Widget'

interface Props {
  slots: readonly ScheduledRelease[]
  onSelect: (workId: string) => void
}

/** What the last week brought (v1.19): views against the week before, new
 *  subscribers, and the release that was watched the most. */
export function NumbersWidget({ slots, onSelect }: Props) {
  const { t } = useTranslation()
  const week = weekNumbers(slots)
  return (
    <Widget title={t('dashboard.numbers')}>
      {week === null ? (
        <p className="text-sm text-faint">{t('dashboard.numbersNone')}</p>
      ) : (
        <>
          <p className="flex flex-wrap items-baseline gap-x-2">
            <span className="font-mono text-2xl leading-none font-semibold tabular-nums">
              {formatNumber(week.views, 0)}
            </span>
            <span className="text-xs text-dim">
              {t('dashboard.numbersViews', { count: week.views })}
            </span>
            {week.change !== null && (
              <span
                title={t('dashboard.numbersChange')}
                className={cn('font-mono text-xs', week.change < 0 ? 'text-warn' : 'text-good')}
              >
                {formatShare(week.change)}
              </span>
            )}
          </p>
          {week.subscribers !== null && (
            <p className="text-sm">
              {t('dashboard.numbersSubscribers', {
                count: week.subscribers,
                said: formatNumber(week.subscribers, 0),
              })}
            </p>
          )}
          {week.best !== null && (
            <p className="flex min-w-0 items-baseline gap-1.5 text-sm">
              <span className="shrink-0 text-dim">{t('dashboard.numbersBest')}</span>
              <Button
                variant="link"
                title={week.best.release.work_title}
                data-goes={`/works/${week.best.release.work_id}`}
                onClick={() => onSelect(week.best!.release.work_id)}
                className="min-w-0 justify-start text-text"
              >
                <span className="truncate">{week.best.release.work_title}</span>
              </Button>
              <span className="ml-auto shrink-0 font-mono text-xs text-dim">
                {formatNumber(week.best.views, 0)}
              </span>
            </p>
          )}
          <p className="text-xs text-faint">
            {t('dashboard.numbersRead', { day: formatDay(week.day) })}
          </p>
        </>
      )}
    </Widget>
  )
}
