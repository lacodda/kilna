import { useTranslation } from 'react-i18next'
import type { CatalogueRow } from '@/lib/catalogue'
import { Button } from '@/components/ui/button'

/**
 * What the places are made of, under the works that stand in them, and the way
 * to score again the ones whose place and score are far apart (v1.39).
 */
export function PlacesFoot({
  rows,
  onAgain,
}: {
  rows: readonly CatalogueRow[]
  onAgain: (workIds: string[]) => void
}) {
  const { t } = useTranslation()
  const apart = rows.filter((row) => row.place?.apart === true).map((row) => row.work_id)
  return (
    <div className="flex w-full items-center gap-3 text-xs text-dim">
      <p className="min-w-0 flex-1">
        {t('catalogue.place.about')}{' '}
        {apart.length > 0 && t('catalogue.place.apartCount', { count: apart.length })}
      </p>
      {apart.length > 0 && (
        <Button size="sm" onClick={() => onAgain(apart)}>
          {t('catalogue.place.again', { count: apart.length })}
        </Button>
      )}
    </div>
  )
}
