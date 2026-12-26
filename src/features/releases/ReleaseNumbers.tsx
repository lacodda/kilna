import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { formatDelta, formatNumber, formatWeekday } from '@/lib/format'

interface Props {
  /** The release's `meta`, which carries its numbers under `analytics`. */
  meta: Record<string, unknown>
  className?: string
}

/** One reading of a release's numbers: the latest, or one before it. */
type Reading = Record<string, unknown>

/** A number of a reading, when it is one. */
function numberOf(reading: Reading, key: string): number | null {
  const value = reading[key]
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

/** The day a reading was made, when it says. */
function readAt(reading: Reading): string | null {
  return typeof reading.read_at === 'string' ? reading.read_at : null
}

/** What a reading says, number by number; a plugin's row of numbers too. */
export function partsOf(reading: Reading, t: TFunction): string[] {
  const views = numberOf(reading, 'views')
  const hours = numberOf(reading, 'watch_hours')
  const ctr = numberOf(reading, 'ctr')
  const watched = numberOf(reading, 'avg_view_pct')
  const likes = numberOf(reading, 'likes')
  const comments = numberOf(reading, 'comments')
  const subscribers = numberOf(reading, 'subscribers')
  return [
    views === null
      ? null
      : t('analytics.views', { count: Math.round(views), n: formatNumber(views, 0) }),
    hours === null
      ? null
      : t('analytics.watchHours', { value: formatNumber(hours, hours < 10 ? 1 : 0) }),
    ctr === null ? null : t('analytics.ctr', { value: formatNumber(ctr, 1) }),
    watched === null ? null : t('analytics.watched', { value: formatNumber(watched, 0) }),
    likes === null ? null : t('analytics.likes', { n: formatNumber(likes, 0) }),
    comments === null ? null : t('analytics.comments', { n: formatNumber(comments, 0) }),
    subscribers === null ? null : t('analytics.subscribers', { n: formatNumber(subscribers, 0) }),
  ].filter((part) => part !== null)
}

/** The readings before the latest, oldest first (ADR 0100). */
function historyOf(numbers: Reading): Reading[] {
  return Array.isArray(numbers.history)
    ? numbers.history.filter(
        (point): point is Reading => point !== null && typeof point === 'object',
      )
    : []
}

/**
 * How a release did, as it was last read (v0.160, FR-22 22.1 p.2) - from
 * the platform's export, or by the plugin its door goes out through
 * (v0.227): views, watch time, click-through, how much was watched, likes,
 * comments and subscribers, and the day it was read - numbers go stale,
 * and a reader should know how stale. Read more than once, it says how it grew
 * since the reading before, with every earlier one under it (v0.180).
 */
export function ReleaseNumbers({ meta, className }: Props) {
  const { t } = useTranslation()
  const analytics = meta.analytics
  if (analytics === null || typeof analytics !== 'object') return null
  const numbers = analytics as Reading
  const parts = partsOf(numbers, t)
  if (parts.length === 0) return null

  const history = historyOf(numbers)
  const before = history.at(-1)
  const views = numberOf(numbers, 'views')
  const had = before === undefined ? null : numberOf(before, 'views')
  const since = before === undefined ? null : readAt(before)
  const last = readAt(numbers)
  return (
    <div className={className ?? 'px-3 pb-2 text-xs text-dim'}>
      <p>
        {parts.join(' · ')}
        {views !== null && had !== null && since !== null && (
          <>
            {' · '}
            {t('analytics.grown', {
              delta: formatDelta(views - had, 0),
              day: formatWeekday(since),
            })}
          </>
        )}
        {last !== null && (
          <span className="text-faint">
            {' · '}
            {t('analytics.readAt', { day: formatWeekday(last) })}
          </span>
        )}
      </p>
      {history.length > 0 && (
        <details>
          <summary className="cursor-pointer text-faint">
            {t('analytics.earlier', { count: history.length })}
          </summary>
          <ul className="flex flex-col gap-0.5 pt-1">
            {[...history].reverse().map((point, index) => (
              <li key={readAt(point) ?? index} className="tabular-nums">
                {[
                  readAt(point) === null ? null : formatWeekday(readAt(point)!),
                  ...partsOf(point, t),
                ]
                  .filter((part) => part !== null)
                  .join(' · ')}
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  )
}
