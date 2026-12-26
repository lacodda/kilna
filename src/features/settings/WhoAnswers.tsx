import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Eye } from 'lucide-react'
import type { ProfileConfig, QuestionPreview } from '@/lib/api/types'
import { previewQuestion } from '@/lib/api/workspace'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { Textarea } from '@/components/ui/textarea'

/**
 * Who answers in the space (v1.39, ADR 0201): what every run is told before
 * its method, and a question typed in the panel before anything else. Part of
 * the profile's draft, like the skills under it.
 */
export function WhoAnswers({
  config,
  onChange,
}: {
  config: ProfileConfig
  onChange: (persona: string | undefined) => void
}) {
  const { t } = useTranslation()
  const [preview, setPreview] = useState<QuestionPreview | null>(null)
  const read = useAppMutation({
    mutationFn: () => previewQuestion(config),
    onSuccess: setPreview,
    failure: 'toast.skillPreviewFailed',
  })

  return (
    <FieldGroup label={t('skills.persona.title')} help={t('skills.persona.hint')}>
      <Textarea
        autoResize
        rows={3}
        maxRows={12}
        aria-label={t('skills.persona.title')}
        placeholder={t('skills.persona.placeholder')}
        value={config.persona ?? ''}
        onChange={(event) => onChange(event.target.value === '' ? undefined : event.target.value)}
      />
      <Button
        size="sm"
        className="self-start"
        aria-expanded={preview !== null}
        disabled={read.isPending}
        onClick={() => {
          if (preview === null) read.mutate()
          else setPreview(null)
        }}
      >
        <Eye aria-hidden />
        {t('skills.persona.preview')}
      </Button>
      {preview !== null && (
        <section
          aria-label={t('skills.persona.preview')}
          className="selectable flex flex-col gap-2 rounded-md border border-line bg-bg p-3 text-xs"
        >
          <p className="whitespace-pre-wrap">{preview.persona ?? t('skills.persona.none')}</p>
          <p className="text-dim">{t('skills.persona.button')}</p>
          <p className="text-dim">
            {t('skills.persona.question', { count: preview.methods.length })}
          </p>
          <ul className="flex max-h-48 list-disc flex-col gap-0.5 overflow-y-auto pl-4 text-dim">
            {preview.methods.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </section>
      )}
    </FieldGroup>
  )
}
