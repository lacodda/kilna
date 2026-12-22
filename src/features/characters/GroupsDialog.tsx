import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react'
import { createGroup } from '@/lib/api/characters'
import { deleteShelf, moveShelf, renameShelf } from '@/lib/api/notes'
import type { ShelfView } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { announceDeleted } from '@/lib/trash'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'

/** The groups of characters: made, named, put in order and thrown away. */
export function GroupsDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const groups = useQuery(queries.characterGroups()).data ?? []
  const [name, setName] = useState('')
  const failure = 'characters.groupFailed'
  const create = useAppMutation({
    mutationFn: createGroup,
    failure,
    refresh: refresh.canon,
    onSuccess: () => setName(''),
  })
  const rename = useAppMutation({
    mutationFn: ({ id, named }: { id: string; named: string }) => renameShelf(id, named),
    failure,
    refresh: refresh.canon,
  })
  const move = useAppMutation({
    mutationFn: ({ id, index }: { id: string; index: number }) => moveShelf(id, index),
    failure,
    refresh: refresh.canon,
  })
  const remove = useAppMutation({
    mutationFn: (group: ShelfView) => deleteShelf(group.id),
    failure,
    onSuccess: (deletionId, group) =>
      announceDeleted({
        client,
        deletionId,
        message: t('characters.groupDeleted', { name: group.name }),
        refresh: refresh.canon,
      }),
  })

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('characters.manageTitle')}
      dismiss="close"
    >
      <p className="text-sm text-dim">{t('characters.manageBody')}</p>
      {groups.length === 0 ? (
        <p className="text-sm text-faint">{t('characters.groupsNone')}</p>
      ) : (
        <ol aria-label={t('characters.manageTitle')} className="flex flex-col gap-1">
          {groups.map((group, at) => (
            <li key={group.id} className="flex items-center gap-1">
              <Input
                // Named again elsewhere - by an undo - it reads anew.
                key={group.name}
                defaultValue={group.name}
                aria-label={t('characters.groupName')}
                className="flex-1"
                onKeyDown={(event) => {
                  if (event.key === 'Enter') event.currentTarget.blur()
                }}
                onBlur={(event) => {
                  const named = event.target.value.trim()
                  if (named === '') event.target.value = group.name
                  else if (named !== group.name) rename.mutate({ id: group.id, named })
                }}
              />
              <span className="w-8 text-right font-mono text-xs text-faint">
                {group.note_ids.length}
              </span>
              <Button
                variant="icon"
                size="icon-sm"
                disabled={at === 0 || move.isPending}
                aria-label={t('characters.groupUp', { name: group.name })}
                title={t('characters.groupUp', { name: group.name })}
                onClick={() => move.mutate({ id: group.id, index: at - 1 })}
              >
                <ArrowUp aria-hidden />
              </Button>
              <Button
                variant="icon"
                size="icon-sm"
                disabled={at === groups.length - 1 || move.isPending}
                aria-label={t('characters.groupDown', { name: group.name })}
                title={t('characters.groupDown', { name: group.name })}
                onClick={() => move.mutate({ id: group.id, index: at + 1 })}
              >
                <ArrowDown aria-hidden />
              </Button>
              <Button
                variant="icon"
                size="icon-sm"
                aria-label={t('characters.groupDelete', { name: group.name })}
                title={t('characters.groupDelete', { name: group.name })}
                onClick={() => remove.mutate(group)}
              >
                <Trash2 aria-hidden />
              </Button>
            </li>
          ))}
        </ol>
      )}
      <Input
        value={name}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => {
          const named = name.trim()
          if (event.key === 'Enter' && named !== '' && !create.isPending) create.mutate(named)
        }}
        placeholder={t('characters.groupNew')}
        aria-label={t('characters.groupNew')}
      />
    </Dialog>
  )
}
