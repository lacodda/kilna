import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { CanonSection, CardView } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { say as sayLabel } from '@/lib/useProfile'

/** How many sections a passport is read from: a glance, not the card again. */
const MOST = 6
/** A card with fewer facts is read whole as fast as its digest. */
const LEAST = 4

/**
 * A character at a glance (v1.21): the first settled statement of each of its
 * sections, and where it has appeared. Read before the card, and written
 * nowhere but in it.
 */
export function Passport({
  view,
  sections,
}: {
  view: CardView
  sections: readonly CanonSection[]
}) {
  const { t } = useTranslation()
  const one = useQuery(queries.characters()).data?.find((other) => other.card.id === view.card.id)
  const rows = sections
    .filter((section) => (section.shape ?? 'facts') === 'facts')
    .flatMap((section) => {
      const first = view.facts.find(
        ({ fact }) => fact.section === section.key && fact.status === 'canon',
      )
      return first === undefined
        ? []
        : [{ key: section.key, label: sayLabel(section.label), says: first.fact.body }]
    })
    .slice(0, MOST)
  if (rows.length < 2 || view.facts.length < LEAST) return null
  return (
    <dl
      aria-label={t('characters.passport')}
      className="mt-2 grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-x-4 gap-y-2 rounded-lg border border-line bg-bg px-3 py-2.5"
    >
      {rows.map((row) => (
        <div key={row.key} className="min-w-0">
          <dt className="caption">{row.label}</dt>
          <dd className="line-clamp-2 text-sm" title={row.says}>
            {row.says}
          </dd>
        </div>
      ))}
      {one !== undefined && (
        <div className="min-w-0">
          <dt className="caption">{t('characters.filter.reach')}</dt>
          <dd className="text-sm">
            {t(`characters.reachName.${one.reach}`)}
            {one.works > 0 && (
              <span className="text-dim"> · {t('characters.inWorks', { count: one.works })}</span>
            )}
          </dd>
        </div>
      )}
    </dl>
  )
}
