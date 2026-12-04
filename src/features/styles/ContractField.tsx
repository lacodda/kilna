import { useTranslation } from 'react-i18next'
import { NAMESPACES, firstProblem } from '@/lib/contractTags'
import { CONTRACT_LISTS, type ContractForm } from '@/lib/styleDraft'
import { FieldGroup } from '@/components/ui/field'
import { TagInput } from '@/components/ui/tag-input'

/**
 * What a style needs of the picture, what it gives, and what it cannot sit
 * beside (FR-07), set by hand (v0.175) - until now only a pack, the shipped
 * set or the assistant could. Each list a box of tags; a tag typed wrong is
 * said under its box, and the contract waits for it while the rest of the
 * style goes on saving.
 */
export function ContractField({
  value,
  onChange,
}: {
  value: ContractForm
  onChange: (next: ContractForm) => void
}) {
  const { t } = useTranslation()
  return (
    <FieldGroup
      label={t('styles.contract.title')}
      help={t('styles.contract.help', { namespaces: NAMESPACES.join(', ') })}
    >
      <div className="flex flex-col gap-2">
        {CONTRACT_LISTS.map((list) => {
          const wrong = firstProblem(value[list])
          return (
            <div key={list} className="flex flex-col gap-1">
              <span className="text-xs text-dim">{t(`styles.contract.${list}`)}</span>
              <TagInput
                size="sm"
                aria-label={t(`styles.contract.${list}`)}
                value={value[list]}
                placeholder={t('styles.contract.placeholder')}
                removeLabel={(tag) => t('styles.contract.remove', { tag })}
                onValueChange={(next) => onChange({ ...value, [list]: next })}
                className="font-mono"
              />
              {wrong !== null && (
                <p role="alert" className="text-xs text-bad">
                  {t(`styles.contract.problem.${wrong.problem}`, { tag: wrong.tag })}
                </p>
              )}
            </div>
          )
        })}
      </div>
    </FieldGroup>
  )
}
