import { useId } from 'react'
import { useTranslation } from 'react-i18next'
import { NAMESPACES, PICTURE_TAGS, firstProblem, normalTags } from '@/lib/contractTags'
import { CONTRACT_LISTS, type ContractForm } from '@/lib/styleDraft'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { TagInput } from '@/components/ui/tag-input'

/**
 * What a style needs of the picture, what it gives, and what it cannot sit
 * beside (FR-07), set by hand (v0.175) - until now only a pack, the shipped
 * set or the assistant could. Each list a box of tags; a tag typed wrong is
 * said under its box, and the contract waits for it while the rest of the
 * style goes on saving.
 *
 * Under each box, the tags it can take in one press (v0.205): the picture's
 * own - for what a style needs or cannot sit beside - and what the other
 * styles of the space give, in the words they give it. A tag was typed from
 * memory until now, and one spelled a little apart from what is given met
 * nothing.
 */
export function ContractField({
  value,
  onChange,
  given,
}: {
  value: ContractForm
  onChange: (next: ContractForm) => void
  /** What the other styles of the space give. */
  given: readonly string[]
}) {
  const { t } = useTranslation()
  const id = useId()
  return (
    <FieldGroup
      label={t('styles.contract.title')}
      help={t('styles.contract.help', { namespaces: NAMESPACES.join(', ') })}
    >
      <div className="flex flex-col gap-2">
        {CONTRACT_LISTS.map((list) => {
          const wrong = firstProblem(value[list])
          return (
            <div
              key={list}
              role="group"
              aria-labelledby={`${id}-${list}`}
              className="flex flex-col gap-1"
            >
              <span id={`${id}-${list}`} className="text-xs text-dim">
                {t(`styles.contract.${list}`)}
              </span>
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
              <Offers
                label={t('styles.contract.fromPicture')}
                tags={list === 'provides' ? [] : PICTURE_TAGS}
                held={value[list]}
                onAdd={(tag) => onChange({ ...value, [list]: [...value[list], tag] })}
              />
              <Offers
                label={t('styles.contract.fromStyles')}
                tags={given}
                held={value[list]}
                onAdd={(tag) => onChange({ ...value, [list]: [...value[list], tag] })}
              />
            </div>
          )
        })}
      </div>
    </FieldGroup>
  )
}

/** A row of tags a box can take in one press, the ones it holds left out. */
function Offers({
  label,
  tags,
  held,
  onAdd,
}: {
  label: string
  tags: readonly string[]
  held: readonly string[]
  onAdd: (tag: string) => void
}) {
  const { t } = useTranslation()
  const holding = normalTags(held)
  const left = tags.filter((tag) => !holding.includes(tag))
  if (left.length === 0) return null
  return (
    <div role="group" aria-label={label} className="flex flex-wrap items-center gap-1">
      <span className="text-2xs text-faint">{label}</span>
      {left.map((tag) => (
        <Button
          key={tag}
          size="xs"
          variant="ghost"
          className="font-mono"
          title={t('styles.contract.add', { tag })}
          onClick={() => onAdd(tag)}
        >
          {tag}
        </Button>
      ))}
    </div>
  )
}
