import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { StyleType } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { NO_FILTER, narrowed } from '@/lib/characters'
import { Cast } from '@/features/characters/Cast'

/**
 * The heroes of the canon, shown where the type they stand in for is
 * (v0.133, FR-05 5.3): a mirror of the canon's cards of the type's
 * `canon_kind`, with their portraits and layers, each opening its card. The
 * canon is the one place a hero is written - nothing is copied into the
 * dictionary, so there is nothing here to fall out of step.
 *
 * The dictionary's search finds heroes too (v0.175): by name, by any of
 * their other names, by who they are and how they look (v1.20).
 */
export function CanonMirror({ type, query = '' }: { type: StyleType; query?: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const kind = type.canon_kind ?? null
  const cast = useQuery({ ...queries.characters(true), enabled: kind !== null })
  const heroes = narrowed(cast.data ?? [], { ...NO_FILTER, text: query }).filter(
    (one) => one.card.kind === kind,
  )
  if (kind === null || heroes.length === 0) return null

  return (
    <section aria-label={t('styles.heroesOfCanon')} className="flex flex-col gap-1.5">
      <h2 className="caption">{t('styles.heroesOfCanon')}</h2>
      <Cast
        people={heroes}
        label={t('styles.heroesOfCanon')}
        view="gallery"
        layers
        groupsOf={() => []}
        onPress={(one) => void navigate(`/canon/${one.card.id}`)}
      />
    </section>
  )
}
