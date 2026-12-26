import { useId } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { Plus, X } from 'lucide-react'
import type { QuestionPart } from '@/lib/api/types'
import { formatNumber } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { useProfile, say as sayLabel } from '@/lib/useProfile'
import { Chip, ChipGroup } from '@/components/ui/chip'

/** About so many tokens: two figures of it, for nobody knows the third. */
const roughly = (tokens: number) =>
  formatNumber(tokens < 100 ? Math.ceil(tokens / 10) * 10 : Number(tokens.toPrecision(2)), 0)

/**
 * What leaves with a question typed here (v1.39, ADR 0203): the text and the
 * methods unless they are taken away, and what else of the work was added. A
 * chip keeps its place whichever way it is switched, so the hand that took a
 * text away finds it where it was.
 */
export function WithQuestion({
  workId,
  versionId,
  told,
  onTold,
}: {
  workId?: string
  versionId?: string
  /** What was chosen in this chat; null where nobody has. */
  told: readonly string[] | null
  onTold: (told: string[]) => void
}) {
  const { t } = useTranslation()
  const title = useId()
  const label = usePartLabel()
  const sight = useQuery(queries.questionSight(workId, versionId)).data
  if (sight === undefined || sight.parts.length === 0) return null

  const given = told ?? sight.usual
  const tokens = sight.parts
    .filter((part) => given.includes(part.key))
    .reduce((sum, part) => sum + part.tokens, sight.always)

  return (
    <div className="flex w-full flex-wrap items-center gap-x-2 gap-y-1.5 text-xs text-dim">
      <span id={title} title={workId === undefined ? undefined : t('assistant.told.hint')}>
        {t('assistant.told.title')}
      </span>
      <ChipGroup multiple aria-labelledby={title} value={given} onValueChange={onTold}>
        {sight.parts.map((part) => {
          const on = given.includes(part.key)
          return (
            <Chip
              key={part.key}
              value={part.key}
              variant="dashed"
              title={t(on ? 'assistant.told.takeAway' : 'assistant.told.add', {
                tokens: roughly(part.tokens),
              })}
            >
              {!on && <Plus aria-hidden className="size-3" />}
              {label(part)}
              {/* A space for whoever reads the name; the row draws its own. */}
              {part.count !== undefined && ' '}
              {part.count !== undefined && (
                <span className="font-mono font-normal tabular-nums">
                  {formatNumber(part.count, 0)}
                </span>
              )}
              {on && <X aria-hidden className="size-3" />}
            </Chip>
          )
        })}
      </ChipGroup>
      <span className="ml-auto">{t('assistant.told.about', { tokens: roughly(tokens) })}</span>
    </div>
  )
}

/** What a part is called: a text by its role's name, the rest by what it is. */
function usePartLabel() {
  const { t } = useTranslation()
  const profile = useProfile()
  return (part: QuestionPart) => {
    if (part.role !== undefined) {
      const role = profile.config.work_kinds
        .flatMap((kind) => kind.version_roles ?? [])
        .find((one) => one.key === part.role)
      const name = role === undefined ? part.role : sayLabel(role.label)
      return part.revision === undefined ? name : `${name} · v${String(part.revision)}`
    }
    if (part.key === 'methods') return t('assistant.told.methods')
    if (part.key === 'collection') return t('assistant.told.collection')
    return t('assistant.told.canon')
  }
}
