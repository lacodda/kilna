import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Undo2 } from 'lucide-react'
import { partAt } from '@/lib/profileBase'
import { sameValue } from '@/lib/profileDraft'
import { Button } from '@/components/ui/button'
import { useFooting } from '@/features/settings/standing'

/**
 * What the editor shows that is not a list - the rhythm, a kind's folder -
 * against the base (v1.40, ADR 0209): said to be yours when it differs, with
 * a press that puts the base's back, and gone from sight while only what is
 * yours is asked for and it is not.
 */
export function OwnBlock({
  at = '',
  fields,
  of,
  onChange,
  children,
}: {
  /** The document the fields are in: the profile, or one kind of it. */
  at?: string
  fields: readonly string[]
  of: object
  onChange: (changes: Record<string, unknown>) => void
  children: ReactNode
}) {
  const { t } = useTranslation()
  const { base, onlyOwn } = useFooting()
  const was = base === null ? undefined : partAt(base, at)
  const mine = of as Record<string, unknown>
  const own = was !== undefined && fields.some((field) => !sameValue(was[field], mine[field]))
  if (onlyOwn && !own) return null

  return (
    <div className="flex flex-col gap-1.5">
      {children}
      {own && (
        <p className="flex items-center gap-2 text-xs text-dim">
          <span className="font-medium text-accent">{t('editor.base.own')}</span>
          <Button
            size="sm"
            variant="ghost"
            onClick={() =>
              onChange(Object.fromEntries(fields.map((field) => [field, was[field] ?? null])))
            }
          >
            <Undo2 aria-hidden />
            {t('editor.base.back')}
          </Button>
        </p>
      )}
    </div>
  )
}
