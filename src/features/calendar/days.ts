import type { TFunction } from 'i18next'
import type { TimeOff } from '@/lib/api/types'
import type { RowAction } from '@/components/RowMenu'

/**
 * The language a grid of days is drawn in, with the week starting on Monday
 * whatever the language would say: a release plan is read in working weeks
 * (`lib/month`), and English alone would otherwise start it on Sunday.
 */
export function mondayFirst(language: string): string {
  return `${language}-u-fw-mon`
}

/**
 * The right-click menu of a day, the same on the month, the week and the
 * agenda: add a work that goes out on it, close it (or edit the span that
 * closes it), and shift everything planned from it on.
 */
export function dayActions(
  t: TFunction,
  span: TimeOff | null,
  run: { add: () => void; timeOff: () => void; shift: () => void },
): RowAction[] {
  return [
    { key: 'add', label: t('calendar.addOnDay'), onSelect: run.add },
    {
      key: 'timeOff',
      label: span === null ? t('timeOff.closeDay') : t('timeOff.editNamed', { title: span.label }),
      onSelect: run.timeOff,
    },
    { key: 'shift', label: t('shift.fromDay'), onSelect: run.shift },
  ]
}

/** The booked release or the planned slot a right click landed on. */
export type Chip = { release: string } | { plan: string } | null

/** Read from the chip under the pointer, before the day's menu opens. */
export function chipOf(target: EventTarget | null): Chip {
  if (!(target instanceof Element)) return null
  const line = target.closest<HTMLElement>('[data-release-id], [data-plan-id]')
  if (line === null) return null
  const release = line.dataset.releaseId
  if (release !== undefined) return { release }
  const plan = line.dataset.planId
  return plan === undefined ? null : { plan }
}

/**
 * What a chip's menu offers before its day's (v0.195). A click on a chip
 * opens its work, where the release's form is too; the form of its own, a
 * dialog over the month, is the second gesture - the one for changing a date
 * or a kind without leaving the calendar.
 */
export function chipActions(
  t: TFunction,
  chip: Chip,
  run: { editRelease: (id: string) => void; editPlan: (id: string) => void },
): RowAction[] {
  if (chip === null) return []
  if ('release' in chip) {
    return [
      {
        key: 'editRelease',
        label: t('calendar.editRelease'),
        onSelect: () => run.editRelease(chip.release),
      },
    ]
  }
  return [{ key: 'editPlan', label: t('workPlan.edit'), onSelect: () => run.editPlan(chip.plan) }]
}
