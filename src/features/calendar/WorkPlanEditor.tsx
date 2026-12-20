import { useTranslation } from 'react-i18next'
import type { ShownVibe, WorkPlan } from '@/lib/api/types'
import { fulfillWorkPlan, updateWorkPlan } from '@/lib/api/workPlans'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { hasDoors, publicationKinds, say as sayLabel, useProfile } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { SlotPicker } from '@/components/SlotPicker'
import { Button } from '@/components/ui/button'
import { DraftText } from '@/features/cover/Section'

/** What the window shows of a planned slot: the slot and its work. */
export interface PlanShown {
  plan: WorkPlan
  title: string
  kind: string
  /** How far along its work is, as the catalogue's row says it (v0.169). */
  stage: number
  /** What its work shows it feels like. */
  vibe?: ShownVibe | null
}

const REFRESHED = [
  keys.workPlans,
  keys.calendar,
  keys.releaseQueue,
  keys.catalogue,
  keys.works,
] as const

/**
 * A planned slot opened from the calendar (v0.138, FR-11 11.3): its work, its
 * day and note, and the one press that makes it real - an audio, a video or
 * a short made from a song with its release on the slot's day, or the work's
 * own release when its kind goes out somewhere - after which the slot is
 * gone. Taking it off the calendar leaves the work as it was.
 */
export function WorkPlanEditor({
  shown,
  onOpenChange,
  onOpenWork,
  onRemove,
}: {
  shown: PlanShown | null
  onOpenChange: (open: boolean) => void
  onOpenWork: (workId: string) => void
  onRemove: (planId: string) => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const save = useAppMutation({
    mutationFn: ({ id, ...patch }: { id: string; scheduled_at?: string; note?: string | null }) =>
      updateWorkPlan(id, patch),
    refresh: REFRESHED,
  })
  const fulfill = useAppMutation({
    mutationFn: ({ id, kind }: { id: string; kind: string | null }) => fulfillWorkPlan(id, kind),
    refresh: REFRESHED,
    onSuccess: () => {
      say.ok(t('workPlan.fulfilled'))
      onOpenChange(false)
    },
  })
  if (shown === null) return <Dialog open={false} onOpenChange={onOpenChange} title="" />
  const { plan } = shown
  const ownDoor = hasDoors(config, shown.kind)
  const makeable = ownDoor ? [] : publicationKinds(config)

  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      title={shown.title}
      description={t('workPlan.description')}
    >
      <div className="flex flex-col gap-3">
        <div className="flex items-center gap-2 text-sm">
          <span className="caption w-20">{t('workPlan.day')}</span>
          <SlotPicker
            except={plan.id}
            className="w-44"
            aria-label={t('workPlan.day')}
            value={plan.scheduled_at}
            onChange={(day) => {
              if (day !== '') save.mutate({ id: plan.id, scheduled_at: day })
            }}
          />
        </div>
        <DraftText
          label={t('workPlan.note')}
          value={plan.note ?? ''}
          rows={2}
          placeholder={t('workPlan.notePlaceholder')}
          onCommit={(note) => save.mutate({ id: plan.id, note: note.trim() === '' ? null : note })}
        />
        <div className="flex flex-wrap gap-2">
          {ownDoor ? (
            <Button
              variant="primary"
              disabled={fulfill.isPending}
              onClick={() => fulfill.mutate({ id: plan.id, kind: null })}
            >
              {t('workPlan.bookOwn')}
            </Button>
          ) : (
            makeable.map((kind) => (
              <Button
                key={kind.key}
                variant="primary"
                disabled={fulfill.isPending}
                onClick={() => fulfill.mutate({ id: plan.id, kind: kind.key })}
              >
                {t('workPlan.make', { kind: sayLabel(kind.label) })}
              </Button>
            ))
          )}
        </div>
        <div className="flex flex-wrap gap-2 border-t border-line pt-3">
          {/* In a release's order and in its words: the two stand side by side
              on the month (v0.237). */}
          <Button
            title={t('workPlan.removeHint')}
            onClick={() => {
              onRemove(plan.id)
              onOpenChange(false)
            }}
          >
            {t('calendar.unschedule')}
          </Button>
          <Button className="ml-auto" onClick={() => onOpenWork(plan.work_id)}>
            {t('calendar.openWork')}
          </Button>
        </div>
      </div>
    </Dialog>
  )
}
