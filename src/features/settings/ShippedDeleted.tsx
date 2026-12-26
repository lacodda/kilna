import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { DeletedEntry } from '@/lib/api/types'
import { restoreShipped } from '@/lib/api/workspace'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { entryName, listOf } from '@/lib/shippedOffer'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { ListRow } from '@/components/ui/list-row'

/**
 * The shipped entries the profile no longer has (v0.181): what the rule of
 * ADR 0087 keeps out because its owner took it away, with a way to bring one
 * back other than writing it again. One press puts the entry back as kilna
 * ships it now, in its place in the list; an undo takes it away again.
 *
 * Folded to a line until asked for: a deleted entry was meant to go, and the
 * list is for the one that was not. Nothing deleted, nothing shown.
 */
export function ShippedDeleted({ only, except }: { only?: string; except?: string } = {}) {
  const { t } = useTranslation()
  const profile = useProfile()
  const [open, setOpen] = useState(false)
  const type = useQuery(queries.profileBase(profile.id)).data?.follows ?? null
  const entries = (useQuery(queries.shippedDeleted(profile.id)).data ?? []).filter(
    (entry) =>
      (only === undefined || entry.collection === only) &&
      (except === undefined || entry.collection !== except),
  )
  const restore = useAppMutation({
    mutationFn: (entry: DeletedEntry) =>
      restoreShipped(profile.id, { collection: entry.collection, key: entry.key }),
    refresh: refresh.profile,
    onSuccess: () => say.ok(t('settings.shipped.deleted.restored')),
    failure: 'toast.shippedRestoreFailed',
  })

  if (entries.length === 0) return null

  return (
    <section
      className="flex max-w-3xl flex-col gap-2"
      aria-label={t('settings.shipped.deleted.title')}
    >
      <FieldGroup
        label={t('settings.shipped.deleted.title')}
        help={t(
          type === null ? 'settings.shipped.deleted.hint' : 'settings.shipped.deleted.hintType',
        )}
      >
        {!open && (
          <div>
            <Button variant="ghost" onClick={() => setOpen(true)}>
              {t('settings.shipped.deleted.show', { count: entries.length })}
            </Button>
          </div>
        )}
      </FieldGroup>
      {open && (
        <ul
          className="flex flex-col rounded-md border border-line"
          aria-label={t('settings.shipped.deleted.title')}
        >
          {entries.map((entry) => {
            const list = listOf(entry.collection, profile.config)
            const word = t(`settings.shipped.list.${list.word}`, { defaultValue: list.word })
            const name = entryName(entry.standard, entry.key)
            return (
              <ListRow
                key={`${entry.collection}/${entry.key}`}
                render={<li />}
                className="border-b border-line last:border-b-0"
                start={
                  <span className="w-36 truncate font-mono text-xs text-faint">{entry.key}</span>
                }
                description={
                  list.of === undefined
                    ? word
                    : t('settings.shipped.inKind', { list: word, kind: list.of })
                }
                end={
                  <Button
                    size="sm"
                    disabled={restore.isPending}
                    onClick={() => restore.mutate(entry)}
                    aria-label={`${t('settings.shipped.deleted.restore')}: ${name}`}
                  >
                    {t('settings.shipped.deleted.restore')}
                  </Button>
                }
              >
                {name}
              </ListRow>
            )
          })}
        </ul>
      )}
    </section>
  )
}
