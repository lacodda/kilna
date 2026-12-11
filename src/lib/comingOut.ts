import type { ScheduledRelease } from '@/lib/api/types'
import { addDays } from '@/lib/month'

/** How far ahead a batch is put out by hand: two weeks, today with them -
 *  a sitting books the platform for that long, and no further plan is
 *  settled enough to hand over. */
const COMING_DAYS = 14

/**
 * The works whose releases the coming days hold and nobody has handed to
 * their platforms yet, in the order they go out. One with its link kept is
 * booked there already, and is not asked about twice.
 */
export function comingOut(slots: readonly ScheduledRelease[], today: string): string[] {
  const last = addDays(today, COMING_DAYS - 1)
  return slots
    .filter(
      (entry) =>
        entry.status === 'planned' &&
        entry.scheduled_at !== null &&
        entry.scheduled_at >= today &&
        entry.scheduled_at <= last &&
        (entry.url ?? '') === '',
    )
    .sort((a, b) => (a.scheduled_at ?? '').localeCompare(b.scheduled_at ?? ''))
    .map((entry) => entry.work_id)
}
