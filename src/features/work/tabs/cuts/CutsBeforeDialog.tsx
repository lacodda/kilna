import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Undo2 } from 'lucide-react'
import { bringCutsBack } from '@/lib/api/cuts'
import type { Undoable } from '@/lib/api/types'
import { totalLength } from '@/lib/cuts'
import { formatStamp } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { formatSeconds } from '@/lib/timecode'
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

/** What was done to the stretches, in this screen's words. */
const DONE: Record<string, string> = {
  'undo.cut.create': 'cuts.before.taken',
  'undo.cut.update': 'cuts.before.edited',
  'undo.cut.reorder': 'cuts.before.reordered',
  'undo.entity.discard': 'cuts.before.dropped',
  'undo.trash.restore': 'cuts.before.restored',
  'undo.gesture.restoreCuts': 'cuts.before.brought',
}

/**
 * The stretches as they stood before each change (v1.9.3, ADR 0176): after an
 * evening of trying, the short is brought back to how it was, whatever was
 * done to it since. The return is a change like any other, so the walk of undo
 * takes it back too.
 */
export function CutsBeforeDialog({ workId, open, onOpenChange }: Props) {
  const { t } = useTranslation()
  const states = useQuery({ ...queries.cutsBefore(workId), enabled: open })
  const bring = useAppMutation({
    mutationFn: (operation: string) => bringCutsBack(workId, operation),
    refresh: refresh.cut,
    onSuccess: () => onOpenChange(false),
  })
  const said = (change: Undoable) => {
    const key = DONE[change.action]
    return key === undefined ? nameGesture(change) : t(key)
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('cuts.before.title')}
      description={t('cuts.before.hint')}
      size="lg"
      dismiss="close"
    >
      <Loaded
        query={states}
        skeleton={<SkeletonList rows={4} />}
        isEmpty={(data) => data.length === 0}
        emptyState={<EmptyState title={t('cuts.before.none')} />}
      >
        {(data) => (
          <ol className="flex flex-col divide-y divide-line">
            {data.map(({ until, cuts }) => {
              const stood = cuts.map(
                (cut) => `${formatSeconds(cut.starts_at)}–${formatSeconds(cut.ends_at)}`,
              )
              const time = formatStamp(until.at)
              return (
                <li key={until.operationId} className="flex min-w-0 items-center gap-3 py-2">
                  <div className="min-w-0 flex-1">
                    <p className="font-mono text-sm break-words tabular-nums">
                      {stood.length === 0 ? t('cuts.before.empty') : stood.join(' · ')}
                    </p>
                    <p className="text-xs text-dim">
                      {t('cuts.before.until', { time, what: said(until) })}
                    </p>
                  </div>
                  {cuts.length > 0 && (
                    <span className="shrink-0 font-mono text-xs text-faint tabular-nums">
                      {formatSeconds(totalLength(cuts))}
                    </span>
                  )}
                  <Button
                    size="sm"
                    disabled={bring.isPending}
                    aria-label={`${t('cuts.before.bring')}: ${time}`}
                    onClick={() => bring.mutate(until.operationId)}
                  >
                    <Undo2 aria-hidden />
                    {t('cuts.before.bring')}
                  </Button>
                </li>
              )
            })}
          </ol>
        )}
      </Loaded>
    </Dialog>
  )
}
