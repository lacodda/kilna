import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Undo2 } from 'lucide-react'
import type { WorkChange } from '@/lib/api/types'
import { formatStamp } from '@/lib/format'
import { takeBackOne } from '@/lib/offerUndo'
import { queries } from '@/lib/query/queries'
import { nameGesture } from '@/lib/undone'
import { Dialog } from '@/components/AppDialog'
import { Loaded } from '@/components/Loaded'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { SkeletonList } from '@/components/ui/skeleton'

interface Props {
  workId: string
  open: boolean
  onOpenChange: (open: boolean) => void
}

/**
 * The changes of a work that still stand, each to be taken back where it lies
 * (v1.9.3, ADR 0176). What came after it stays - and when something later
 * stands on it, that is what the line names instead of a button that would
 * overwrite it.
 */
export function ChangesDialog({ workId, open, onOpenChange }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  // Its own title in every line would only be read past.
  const title = useQuery({ ...queries.work(workId), enabled: open }).data?.title
  const changes = useQuery({ ...queries.workChanges(workId), enabled: open })

  const blocked = ({ possible, under }: WorkChange): string | null => {
    if (!possible) return t('undo.one.cannot')
    return under === undefined ? null : t('undo.one.under', { what: nameGesture(under, title) })
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('undo.one.title')}
      description={t('undo.one.hint')}
      size="lg"
      dismiss="close"
    >
      <Loaded
        query={changes}
        skeleton={<SkeletonList rows={5} />}
        isEmpty={(data) => data.length === 0}
        emptyState={<EmptyState title={t('undo.one.none')} />}
      >
        {(data) => (
          <ul className="flex flex-col divide-y divide-line">
            {data.map((one) => {
              const { change } = one
              const why = blocked(one)
              const what = nameGesture(change, title)
              return (
                <li key={change.operationId} className="flex min-w-0 items-center gap-3 py-2">
                  <div className="min-w-0 flex-1">
                    <p className="text-sm break-words">
                      {what}
                      {change.also > 0 && !change.whole && (
                        <span className="text-faint">
                          {' '}
                          {t('undo.one.with', { count: change.also })}
                        </span>
                      )}
                    </p>
                    {why !== null && <p className="text-xs break-words text-dim">{why}</p>}
                  </div>
                  <time
                    dateTime={change.at}
                    className="shrink-0 font-mono text-xs text-faint tabular-nums"
                  >
                    {formatStamp(change.at)}
                  </time>
                  <Button
                    size="sm"
                    disabled={why !== null}
                    aria-label={`${t('toast.undo')}: ${what}`}
                    onClick={() => void takeBackOne(client, change)}
                  >
                    <Undo2 aria-hidden />
                    {t('toast.undo')}
                  </Button>
                </li>
              )
            })}
          </ul>
        )}
      </Loaded>
    </Dialog>
  )
}
