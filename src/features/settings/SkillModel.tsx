import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { ModelCost } from '@/lib/api/types'
import { formatCost, formatDuration } from '@/lib/format'
import { FAMILIES, modelName } from '@/lib/models'
import { queries } from '@/lib/query/queries'
import { FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

/**
 * The model a skill's runs start with (v1.39, ADR 0201): the one set for every
 * run, the newest of a family, or one by name - and what its runs came to on
 * each, so that a cheaper one is chosen by what it saved.
 */
export function SkillModel({
  action,
  model,
  onChange,
}: {
  action: string
  model: string | null
  onChange: (model: string | undefined) => void
}) {
  const { t } = useTranslation()
  const settings = useQuery(queries.assistantSettings()).data
  const byFamily = model !== null && (FAMILIES as readonly string[]).includes(model)
  // Asked for by the last segment, before there is a name in the box.
  const [naming, setNaming] = useState(false)
  const own = naming || (model !== null && !byFamily)

  return (
    <FieldGroup label={t('skills.model.title')} help={t('skills.model.hint')}>
      <SegmentedControl
        aria-label={t('skills.model.title')}
        value={own ? 'own' : (model ?? 'every')}
        onValueChange={(next) => {
          setNaming(next === 'own')
          onChange(next === 'every' || next === 'own' ? undefined : next)
        }}
      >
        <Segment value="every">
          {settings?.model == null
            ? t('skills.model.every')
            : t('skills.model.everyNamed', { model: modelName(settings.model) })}
        </Segment>
        {FAMILIES.map((family) => (
          <Segment key={family} value={family}>
            {family}
          </Segment>
        ))}
        <Segment value="own">{t('skills.model.own')}</Segment>
      </SegmentedControl>
      {own && (
        <Input
          className="w-72 font-mono text-xs"
          autoFocus={naming}
          spellCheck={false}
          value={model ?? ''}
          aria-label={t('skills.model.name')}
          placeholder={t('skills.model.name')}
          onChange={(event) => {
            const name = event.target.value.trim()
            // Emptied, the box stays: another name is about to be typed.
            setNaming(true)
            onChange(name === '' ? undefined : name)
          }}
        />
      )}
      <Lately action={action} />
    </FieldGroup>
  )
}

/** What the skill's runs came to in thirty days, a model at a time. */
function Lately({ action }: { action: string }) {
  const { t } = useTranslation()
  const costs = useQuery(queries.actionCosts(action)).data
  if (costs === undefined) return null
  const runs = costs.reduce((sum, one) => sum + one.runs, 0)
  if (runs === 0) return <p className="text-xs text-dim">{t('skills.model.never')}</p>
  return (
    <p className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-dim">
      <span>{t('skills.model.lately', { count: runs })}</span>
      {costs.map((one) => (
        <Average key={one.model ?? ''} cost={one} />
      ))}
    </p>
  )
}

function Average({ cost }: { cost: ModelCost }) {
  const { t } = useTranslation()
  const took = [
    cost.cost_usd === null ? null : formatCost(cost.cost_usd),
    cost.seconds === null ? null : formatDuration(cost.seconds * 1000),
  ].filter((one) => one !== null)
  return (
    <span title={t('skills.model.averageHint', { count: cost.runs })}>
      {cost.model === null ? t('skills.model.unkept') : modelName(cost.model)}:{' '}
      <span className="font-mono text-text">{took.join(', ')}</span>
    </span>
  )
}
