import { useTranslation } from 'react-i18next'
import type { DescriptionState } from '@/lib/api/types'
import { cn } from '@/lib/utils'

const INK: Record<DescriptionState, string> = {
  fresh: 'text-good',
  stale: 'text-warn',
  missing: 'text-faint',
  noPictures: 'text-faint',
}

/** Whether a character can be drawn as it is now, in words. */
export function DescriptionMark({
  state,
  className,
}: {
  state: DescriptionState
  className?: string
}) {
  const { t } = useTranslation()
  return (
    <span className={cn('text-xs', INK[state], className)}>
      {t(`characters.descriptionSaid.${state}`)}
    </span>
  )
}
