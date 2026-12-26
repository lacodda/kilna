import { useTranslation } from 'react-i18next'
import type { Calibration, HandDrift, WorkKind } from '@/lib/api/types'
import { formatDelta, formatMonthName, formatNumber } from '@/lib/format'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { AUTO_RATER } from '@/components/AiOpinion'
import { LineChart } from '@/components/ui/line-chart'

/** From how much of a mark an axis is said to have moved. */
const MOVED = 0.5
/** From how many points of a total two raters are said to differ. */
const APART = 5

/**
 * How far the marks of a kind have moved in a year (v1.39, ADR 0206): on each
 * axis, month by month, and between the ones who gave them. Told, and nothing
 * is corrected by it.
 */
export function Drift({ kind, read }: { kind: WorkKind; read: Calibration }) {
  const { t } = useTranslation()
  const { axes, months, hands } = read
  if (axes.length === 0 && hands.length === 0) {
    return <p className="text-sm text-dim">{t('calibration.unknown')}</p>
  }
  const named = (key: string) => {
    const axis = kind.axes?.find((one) => one.key === key)
    return axis === undefined ? key : sayLabel(axis.label)
  }
  const reach = Math.max(1, ...axes.map((axis) => Math.abs(axis.by)))
  const said = (['stricter', 'softer'] as const).flatMap((way) => {
    const moved = axes.filter((axis) => (way === 'stricter' ? -axis.by : axis.by) >= MOVED)
    if (moved.length === 0) return []
    const by = moved.reduce((sum, axis) => sum + Math.abs(axis.by), 0) / moved.length
    return [
      t(`calibration.${way}`, {
        axes: moved.map((axis) => named(axis.axis)).join(', '),
        by: formatNumber(by, 1),
      }),
    ]
  })

  return (
    <>
      {axes.length > 0 && (
        <section className="flex flex-col gap-1.5">
          <h2 className="text-sm font-semibold">{t('calibration.moved')}</h2>
          <ul className="flex flex-col gap-1.5">
            {axes.map((axis) => (
              <li key={axis.axis} className="flex items-center gap-2.5 text-xs">
                <span className="w-28 truncate" title={named(axis.axis)}>
                  {named(axis.axis)}
                </span>
                <span
                  aria-hidden
                  className="relative h-4 min-w-0 flex-1 before:absolute before:inset-y-0 before:left-1/2 before:w-px before:bg-line-2"
                >
                  <span
                    className={cn(
                      'absolute top-1 h-2 rounded-sm forced-datum',
                      Math.abs(axis.by) >= MOVED ? 'bg-warn' : 'bg-line-2',
                      axis.by < 0 ? 'right-1/2' : 'left-1/2',
                    )}
                    style={{ width: `${(Math.abs(axis.by) / reach) * 48}%` }}
                  />
                </span>
                <span
                  title={t('calibration.over', { count: axis.works })}
                  className={cn(
                    'w-10 text-right font-mono',
                    Math.abs(axis.by) >= MOVED ? 'text-warn' : 'text-dim',
                  )}
                >
                  {formatDelta(axis.by, 1)}
                </span>
              </li>
            ))}
          </ul>
          <p className="text-xs text-dim">
            {said.length === 0 ? t('calibration.steady') : said.join(' ')}
          </p>
        </section>
      )}

      {months.length > 1 && (
        <section className="flex flex-col gap-1.5">
          <h2 className="text-sm font-semibold">{t('calibration.byMonth')}</h2>
          <LineChart
            size="sm"
            ticks={3}
            label={t('calibration.byMonth')}
            points={months.map((month, at) => ({ at, value: month.by }))}
            formatTick={(value) => formatDelta(value, 1)}
            footer={[months[0]!, months.at(-1)!].map((month) => (
              <span key={month.month}>{formatMonthName(Number(month.month.slice(5)))}</span>
            ))}
          />
        </section>
      )}

      {hands.length > 0 && (
        <section className="flex flex-col gap-1">
          <h2 className="text-sm font-semibold">{t('calibration.hands')}</h2>
          <ul>
            {hands.map((hand) => (
              <li
                key={`${hand.was ?? ''}>${hand.is ?? ''}`}
                className="flex items-center gap-2.5 border-b border-line py-1.5 text-sm"
              >
                <span className="min-w-0 flex-1 truncate">
                  <Hands hand={hand} />
                </span>
                <span className="text-xs text-dim">
                  {t('calibration.texts', { count: hand.works })}
                </span>
                <span
                  className={cn(
                    'w-12 text-right font-mono text-xs',
                    Math.abs(hand.by) >= APART ? 'text-warn' : 'text-dim',
                  )}
                >
                  {formatDelta(hand.by, 1)}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  )
}

/** Who scored the same texts after whom. None is the author. */
function Hands({ hand }: { hand: HandDrift }) {
  const { t } = useTranslation()
  const name = (rater: string | null, author: string) =>
    rater === null ? author : rater === AUTO_RATER ? t('score.aiOpinion') : rater
  return t('calibration.after', {
    is: name(hand.is, t('calibration.you')),
    was: name(hand.was, t('calibration.afterYou')),
  })
}
