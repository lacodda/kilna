import type { ScheduledRelease } from '@/lib/api/types'
import type { RowAction } from '@/components/RowMenu'
import { missing } from '@/lib/readiness'
import { useQuietActions } from '@/lib/useQuiet'

/** What a chip's menu offers to stop reminding of: what its release lacks,
 *  while it has not gone out (v0.268). */
export function useQuietChip(slots: readonly ScheduledRelease[]): (id: string) => RowAction[] {
  const actions = useQuietActions()
  return (id) => {
    const slot = slots.find((one) => one.id === id)
    if (slot === undefined || slot.status === 'released') return []
    return actions(missing(slot.readiness), slot)
  }
}
