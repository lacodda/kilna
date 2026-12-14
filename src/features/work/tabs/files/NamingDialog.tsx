import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { ArrowRight } from 'lucide-react'
import { renameByTemplate } from '@/lib/api/folders'
import type { Renaming } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { humanError, isRefusal } from '@/lib/errors'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { Dialog } from '@/components/AppDialog'

/**
 * The files of a work's folder named again by the space's template
 * (v0.191): each as it is called and as it would be, read fresh when the
 * dialog opens, and renamed exactly as shown - one gesture, one undo. A
 * file named by the template already, and the file the work is finished
 * as, are not in the list.
 */
export function NamingDialog({
  workId,
  open,
  onOpenChange,
}: {
  workId: string
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const plan = useQuery({
    ...queries.renamePlan(workId),
    enabled: open,
    // What the folder holds now, not what it held the last time.
    staleTime: 0,
    gcTime: 0,
  })
  const shown = plan.data ?? []

  const rename = useAppMutation({
    mutationFn: (renamings: Renaming[]) => renameByTemplate(workId, renamings),
    failure: 'naming.renameFailed',
    onSuccess: (count) => {
      onOpenChange(false)
      announceEdited({
        client,
        message: t('naming.renamed', { count }),
        refresh: [keys.folderFor(workId), keys.assetsFor(workId), keys.covers],
      })
    },
  })

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      size="lg"
      title={t('naming.title')}
      description={t('naming.body')}
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t('naming.cancel')}
          </Button>
          <Button
            variant="primary"
            disabled={shown.length === 0 || rename.isPending}
            onClick={() => rename.mutate(shown)}
          >
            {t('naming.confirm', { count: shown.length })}
          </Button>
        </>
      }
    >
      {plan.isPending ? (
        <div className="flex flex-col gap-2">
          <Skeleton className="h-4 w-full" />
          <Skeleton className="h-4 w-3/4" />
        </div>
      ) : plan.isError ? (
        // A refusal says why - a shared folder, no template; anything else
        // is a folder that could not be read.
        <p className="text-sm text-bad">
          {isRefusal(plan.error) ? humanError(plan.error) : t('naming.failed')}
        </p>
      ) : shown.length === 0 ? (
        <p className="text-sm text-dim">{t('naming.nothing')}</p>
      ) : (
        <ul aria-label={t('naming.list')} className="flex max-h-80 flex-col gap-1 overflow-y-auto">
          {shown.map((one) => (
            <li
              key={one.from}
              className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 text-sm"
            >
              <span className="truncate font-mono text-xs text-dim" title={one.from_relative}>
                {one.from_relative}
              </span>
              <ArrowRight aria-label={t('naming.becomes')} className="size-3.5 text-faint" />
              <span className="truncate font-mono text-xs text-text" title={one.to_relative}>
                {one.to_relative}
              </span>
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  )
}
