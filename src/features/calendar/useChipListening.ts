import type { ScheduledRelease } from '@/lib/api/types'
import type { PlanShown } from '@/features/calendar/WorkPlanEditor'
import type { RowAction } from '@/components/RowMenu'
import type { Chip } from '@/features/calendar/days'
import { useListening } from '@/features/listen/useListening'

/** What a chip's menu offers to hear: the work of its release or its planned
 *  slot, put in the player's queue (v1.34). */
export function useChipListening(
  slots: readonly ScheduledRelease[],
  plans?: ReadonlyMap<string, readonly { shown: PlanShown }[]>,
): (chip: NonNullable<Chip>) => RowAction[] {
  const { actions } = useListening()
  return (chip) => {
    if ('release' in chip) {
      const slot = slots.find((one) => one.id === chip.release)
      return slot === undefined ? [] : actions({ workId: slot.work_id, title: slot.work_title })
    }
    const shown = [...(plans?.values() ?? [])]
      .flat()
      .find((one) => one.shown.plan.id === chip.plan)?.shown
    return shown === undefined ? [] : actions({ workId: shown.plan.work_id, title: shown.title })
  }
}
