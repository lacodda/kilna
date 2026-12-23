import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ListEnd, ListRestart, Pencil, Play, Trash2 } from 'lucide-react'
import { deleteMixtape, updateMixtape } from '@/lib/api/mixtapes'
import type { Mixtape, MixtapePatch } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { asMixtape, enqueue, replaceQueue, useQueue, type Queued } from '@/lib/queue'
import { say } from '@/lib/toast'
import { PromptDialog } from '@/components/AppDialog'
import { RowMenu } from '@/components/RowMenu'
import { Button } from '@/components/ui/button'

/** The lists kept under a name: played in place of the queue, or after it. */
export function Mixtapes({ titles }: { titles: ReadonlyMap<string, string> }) {
  const { t } = useTranslation()
  const { items } = useQueue()
  const mixtapes = useQuery(queries.mixtapes())
  const [renaming, setRenaming] = useState<Mixtape | null>(null)

  const change = useAppMutation({
    mutationFn: ({ id, patch }: { id: string; patch: MixtapePatch }) => updateMixtape(id, patch),
    failure: 'listen.keepFailed',
    refresh: [keys.mixtapes],
    onSuccess: (kept) => say.ok(t('listen.kept', { name: kept.name })),
  })
  const remove = useAppMutation({
    mutationFn: (one: Mixtape) => deleteMixtape(one.id),
    failure: 'listen.removeFailed',
    refresh: [keys.mixtapes],
    onSuccess: (_, one) => say.ok(t('listen.removed', { name: one.name })),
  })

  // A work in the trash keeps its place in the mixtape and is not played.
  const playable = (one: Mixtape): Queued[] =>
    one.items.flatMap(({ work_id, file }) => {
      const title = titles.get(work_id)
      return title === undefined ? [] : [{ workId: work_id, title, file }]
    })

  if (mixtapes.data === undefined || mixtapes.data.length === 0) return null
  return (
    <section
      aria-label={t('listen.mixtapes')}
      className="flex max-h-2/5 shrink-0 flex-col gap-1 border-t border-line pt-3"
    >
      <span className="caption">{t('listen.mixtapes')}</span>
      <ul className="min-h-0 overflow-y-auto">
        {mixtapes.data.map((one) => {
          const works = playable(one)
          return (
            <li key={one.id} className="flex min-w-0 items-center gap-1.5 py-0.5">
              <Button
                size="icon-sm"
                variant="soft"
                disabled={works.length === 0}
                aria-label={t('player.play', { name: one.name })}
                title={t('player.play', { name: one.name })}
                onClick={() => replaceQueue(works)}
              >
                <Play aria-hidden />
              </Button>
              <span className="min-w-0 flex-1 truncate text-sm">{one.name}</span>
              <span className="shrink-0 text-xs text-dim tabular-nums">{works.length}</span>
              <RowMenu
                label={one.name}
                actions={[
                  {
                    key: 'add',
                    icon: ListEnd,
                    label: t('listen.later'),
                    onSelect: () => {
                      enqueue(works, 'end')
                    },
                  },
                  ...(items.length === 0
                    ? []
                    : [
                        {
                          key: 'replace',
                          icon: ListRestart,
                          label: t('listen.replace'),
                          onSelect: () =>
                            change.mutate({ id: one.id, patch: { items: asMixtape(items) } }),
                        },
                      ]),
                  {
                    key: 'rename',
                    icon: Pencil,
                    label: t('listen.rename'),
                    onSelect: () => setRenaming(one),
                  },
                  {
                    key: 'delete',
                    icon: Trash2,
                    tone: 'danger' as const,
                    label: t('listen.delete'),
                    onSelect: () => remove.mutate(one),
                  },
                ]}
              />
            </li>
          )
        })}
      </ul>
      <PromptDialog
        open={renaming !== null}
        onOpenChange={(open) => {
          if (!open) setRenaming(null)
        }}
        title={t('listen.rename')}
        label={t('listen.name')}
        initialValue={renaming?.name ?? ''}
        confirmLabel={t('listen.renameConfirm')}
        onSubmit={(name) => {
          if (renaming !== null && name.trim() !== '') {
            change.mutate({ id: renaming.id, patch: { name } })
          }
        }}
      />
    </section>
  )
}
