import { useTranslation } from 'react-i18next'
import { differing, type BrickWords } from '@/lib/brickWords'
import { WordDiff } from '@/components/WordDiff'

/**
 * A style's own words beside the words its set or its pack ships for it now
 * (v0.175), field by field and word by word: what taking theirs would strike
 * and what it would bring. Only the fields that differ are shown.
 */
export function BrickDiff({ mine, theirs }: { mine: BrickWords; theirs: BrickWords }) {
  const { t } = useTranslation()
  const fields = differing(mine, theirs)
  if (fields.length === 0) {
    return <p className="text-xs text-dim">{t('styles.diff.same')}</p>
  }
  return (
    <dl className="flex flex-col gap-2" aria-label={t('styles.diff.title')}>
      {fields.map((field) => (
        <div key={field} className="flex flex-col gap-0.5">
          <dt className="caption">{t(`styles.diff.field.${field}`)}</dt>
          <dd>
            <WordDiff was={mine[field]} becomes={theirs[field]} className="text-xs" />
          </dd>
        </div>
      ))}
    </dl>
  )
}
