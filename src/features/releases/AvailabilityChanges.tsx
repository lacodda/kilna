import { useTranslation } from 'react-i18next'
import type { AvailabilityChange } from '@/lib/api/types'
import { CLOSED_LOOK, sayClosing } from '@/lib/availability'
import { cn } from '@/lib/utils'

/**
 * The releases a platform was found to show to others than kilna knew
 * (v0.249): each by its title, with how it stands now.
 */
export function AvailabilityChanges({ changed }: { changed: readonly AvailabilityChange[] }) {
  const { t } = useTranslation()
  if (changed.length === 0) return null
  return (
    <ul
      aria-label={t('availability.changed')}
      className="flex max-h-[30vh] flex-col gap-1 overflow-y-auto"
    >
      {changed.map((one) => (
        <li key={one.release} className="text-xs">
          <b className="font-semibold text-text">{one.title}</b>
          <span
            className={cn(one.now === undefined ? 'text-good' : CLOSED_LOOK[one.now.state].ink)}
          >
            {` · ${one.now === undefined ? t('availability.openAgain') : sayClosing(one.now, t)}`}
          </span>
        </li>
      ))}
    </ul>
  )
}
