import { useTranslation } from 'react-i18next'
import type { ProfileConfig } from '@/lib/api/types'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { NumberField } from '@/components/ui/number-field'

/** The most a profile may say its generator takes: `cover::MOST_REFERENCES`. */
const MOST_REFERENCES = 16

/**
 * How many reference pictures the owner's image generator takes with one
 * prompt (v0.254, ADR 0149). Not said, a cover counts the pictures it hands
 * over and does not judge them: kilna does not know the generator, and a
 * number made up for it would read as the truth about it. Said, the cover
 * shows "5 of 4" and says which part needs a look. Offered only where a kind
 * has a cover.
 */
export function CoverReferencesEditor({
  config,
  onChange,
}: {
  config: ProfileConfig
  onChange: (most: number | null) => void
}) {
  const { t } = useTranslation()
  if (!config.work_kinds.some((kind) => kind.cover === true)) return null
  const most = config.cover_references ?? null

  return (
    <FieldGroup label={t('editor.coverReferences')} help={t('editor.coverReferencesHint')}>
      <div className="flex flex-wrap items-center gap-2">
        <NumberField
          className="w-48"
          min={0}
          max={MOST_REFERENCES}
          step={1}
          value={most}
          placeholder={t('editor.coverReferencesUnsaid')}
          unit={t('editor.coverReferencesUnit')}
          aria-label={t('editor.coverReferences')}
          // Emptied, the limit is not said: that is an answer here.
          onValueChange={onChange}
        />
        {most !== null && (
          <Button size="xs" variant="ghost" onClick={() => onChange(null)}>
            {t('editor.coverReferencesUnset')}
          </Button>
        )}
      </div>
    </FieldGroup>
  )
}
