import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import type { MetaField, Work } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { brickCalled, styleName } from '@/lib/styleBrick'
import { say as sayLabel } from '@/lib/useProfile'

/**
 * What the assistant is told of the form a work is written in (v1.40, ADR
 * 0215): the entry's own words, as they go with every action. Without it a
 * person picks a word and has to believe there is something behind it; a word
 * the dictionary does not know says so.
 *
 * Nothing is drawn for a work whose fields name no form.
 */
export function RulesTold({ work, fields }: { work: Work; fields: readonly MetaField[] }) {
  const { t } = useTranslation()
  const named = fields.flatMap((field) => {
    const said = work.meta[field.key]
    return field.type === 'rules' && typeof said === 'string' && said.trim() !== ''
      ? [{ field, said }]
      : []
  })
  if (named.length === 0) return null
  return (
    <section aria-label={t('fields.rulesTold')} className="mt-3 flex flex-col gap-1.5">
      <h4 className="caption">{t('fields.rulesTold')}</h4>
      {named.map(({ field, said }) => (
        <Told key={field.key} field={field} said={said} />
      ))}
    </section>
  )
}

function Told({ field, said }: { field: MetaField; said: string }) {
  const { t } = useTranslation()
  const bricks = useQuery(queries.styleBricksMatching(field.of ?? null, ''))
  // Not known yet is not the same as unknown.
  if (bricks.data === undefined) return null
  const brick = brickCalled(bricks.data, said)
  const rules = brick?.description?.trim() ?? ''
  const explained = sayLabel(brick?.explanation)

  return (
    <div className="flex flex-col gap-1.5 rounded-md border border-line bg-soft px-3 py-2.5 text-sm">
      <p className="flex flex-wrap items-baseline gap-x-2">
        <span className="font-semibold">
          {sayLabel(field.label)}: {brick === undefined ? said : styleName(brick)}
        </span>
        <Link
          to={brick === undefined ? '/styles' : `/styles/${brick.id}`}
          className="ml-auto text-xs text-accent hover:underline"
        >
          {t(brick === undefined ? 'fields.rulesAdd' : 'fields.rulesOpen')}
        </Link>
      </p>
      {explained !== '' && <p className="text-dim">{explained}</p>}
      <p className={rules === '' ? 'text-dim' : 'leading-relaxed whitespace-pre-line'}>
        {rules !== ''
          ? rules
          : t(brick === undefined ? 'fields.rulesUnknown' : 'fields.rulesEmpty')}
      </p>
    </div>
  )
}
