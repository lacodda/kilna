import type { TFunction } from 'i18next'
import type { ProposedSlot, ReleaseSlot } from '@/lib/api/types'
import { formatDay } from '@/lib/format'

/** What a person keeps a proposed slot by, beside the fields of a release. */
export const SLOT = 'release:slot'

/**
 * When a release goes out, in a line: its day, its hour, whose clock the hour
 * is on. `hours` when either side of a change names an hour: the one that
 * names none then says it follows the usual one, rather than nothing.
 */
function slotWords(slot: ReleaseSlot, hours: boolean, t: TFunction): string {
  const day = slot.day === undefined ? t('releases.unscheduled') : formatDay(slot.day)
  if (slot.time === undefined) {
    return hours ? `${day}, ${t('releases.proposals.usualHour')}` : day
  }
  return `${day}, ${slot.time}${slot.zone === undefined ? '' : ` (${slot.zone})`}`
}

/** Both sides of a proposed slot: when it is booked for, and when it would be. */
export function slotChange(slot: ProposedSlot, t: TFunction): { was: string; becomes: string } {
  const hours = slot.was.time !== undefined || slot.becomes.time !== undefined
  return { was: slotWords(slot.was, hours, t), becomes: slotWords(slot.becomes, hours, t) }
}
