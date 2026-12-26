import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { MetaField } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { brickCalled, offeredRules, styleName } from '@/lib/styleBrick'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { OfferedField, OfferedRow } from '@/components/OfferedField'

interface Props {
  field: MetaField
  label: string
  value: string | null
  /** The field's new words, `null` for none. */
  onCommit: (value: string | null) => void
  className?: string
}

/**
 * A work's field that names an entry of the style dictionary (v1.40, ADR
 * 0215): the form a poem is written in, the format of a letter. Each is
 * offered with a line of what it comes to, and what it asks for goes to the
 * assistant with every action on the work.
 *
 * Any other words are taken too: a form of one's own that is not worth an
 * entry is still what the poem is written in, and is told by its word.
 */
export function RulesField({ field, label, value, onCommit, className }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const types = styleTypesOf(config)
  const type = types.find((one) => one.key === field.of)
  const bricks = useQuery(queries.styleBricksMatching(field.of ?? null, '')).data ?? []
  // Shown in the window's language, whichever it was picked in.
  const named = brickCalled(bricks, value)
  const rules = offeredRules(bricks, types)

  return (
    <OfferedField
      label={label}
      value={named === undefined ? value : styleName(named)}
      onCommit={(words) => {
        const next = brickCalled(bricks, words)
        onCommit(next === undefined ? words : styleName(next))
      }}
      className={className}
      offers={sayLabel(type?.label)}
      offered={(typed) => {
        const part = typed.trim().toLowerCase()
        return rules
          .filter((brick) =>
            [styleName(brick), sayLabel(brick.explanation)].some((words) =>
              words.toLowerCase().includes(part),
            ),
          )
          .map(styleName)
      }}
      foot={t('fields.rulesFrom', { type: sayLabel(type?.label) })}
    >
      {(name) => (
        <OfferedRow
          key={name}
          words={name}
          said={sayLabel(rules.find((brick) => styleName(brick) === name)?.explanation)}
        />
      )}
    </OfferedField>
  )
}
