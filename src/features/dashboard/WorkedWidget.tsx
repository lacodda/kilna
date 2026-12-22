import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { formatNumber, formatWeekday } from '@/lib/format'
import { monthOf, shiftMonth, today } from '@/lib/month'
import { queries } from '@/lib/query/queries'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Nothing } from '@/features/dashboard/Nothing'
import { usePanelPlace } from '@/features/dashboard/panelFrame'
import { Widget } from '@/features/dashboard/Widget'

/** The first day of the month after this one. */
function nextMonth(): string {
  const { year, month } = shiftMonth(monthOf(today()), 1)
  return `${year}-${String(month).padStart(2, '0')}-01`
}

/**
 * What worked (v0.180, FR-22 22.1 p.3): the genres and the themes whose
 * releases were watched more than the usual of the same place, where the
 * next month is thought about. Absent until an export was read - and once
 * one was, it says what is still missing rather than nothing at all.
 */
export function WorkedWidget() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const found = useQuery(queries.whatWorked()).data
  const { tools } = usePanelPlace()
  if (found === undefined || found.releases === 0) {
    return tools === null ? null : (
      <Widget title={t('analytics.worked')}>
        <Nothing />
      </Widget>
    )
  }
  return (
    <Widget
      title={t('analytics.worked')}
      aside={
        found.groups.length === 0 ? undefined : (
          <span className="text-xs">
            <Button
              variant="link"
              onClick={() => void navigate('/calendar', { state: { day: nextMonth() } })}
            >
              {t('analytics.workedPlan')}
            </Button>
          </span>
        )
      }
      scroll={t('analytics.worked')}
    >
      {found.groups.length === 0 ? (
        <p className="text-sm text-dim">{t('analytics.workedNothing')}</p>
      ) : (
        found.groups.map((group) => {
          const label = group.label === null ? t('analytics.workedThemes') : sayLabel(group.label)
          return (
            // The group's name beside its values rather than over them: the
            // column is short, and three groups are seen whole this way.
            <section key={label} className="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-2">
              <h3 className="truncate text-xs leading-5 text-dim" title={label}>
                {label}
              </h3>
              <ul className="flex min-w-0 flex-col gap-0.5">
                {group.values.map((value) => (
                  <li
                    key={sayLabel(value.name)}
                    className="flex min-w-0 items-baseline gap-2 text-sm leading-5"
                  >
                    <span className="min-w-0 flex-1 truncate" title={sayLabel(value.name)}>
                      {sayLabel(value.name)}
                    </span>
                    <span className="shrink-0 text-xs text-faint">
                      {t('analytics.workedWorks', { count: value.works })}
                    </span>
                    <b
                      className="w-12 shrink-0 text-right font-semibold tabular-nums"
                      title={t('analytics.workedHint')}
                    >
                      {t('analytics.workedTimes', { times: formatNumber(value.times, 1) })}
                    </b>
                  </li>
                ))}
              </ul>
            </section>
          )
        })
      )}
      {found.read_at !== null && (
        <p className="text-xs text-faint">
          {t('analytics.readAt', { day: formatWeekday(found.read_at) })}
        </p>
      )}
    </Widget>
  )
}
