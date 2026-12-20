import { useTranslation } from 'react-i18next'
import type { ReleaseAvailability } from '@/lib/api/types'
import { CLOSED_LOOK, sayClosing } from '@/lib/availability'
import { cn } from '@/lib/utils'

interface Props {
  closing: ReleaseAvailability
  /** The glyph's size, as a class. */
  size?: string
  className?: string
}

/**
 * That a release went out and is not open to everyone any more, in one glyph
 * (v0.249): where a list, a chip or a row says "out" with two ticks, this
 * stands in their place. The words are in the tooltip and for a screen
 * reader.
 */
export function ClosedMark({ closing, size = 'size-3', className }: Props) {
  const { t } = useTranslation()
  const { icon: Icon, ink } = CLOSED_LOOK[closing.state]
  const said = sayClosing(closing, t)
  return (
    <span className={cn('inline-flex shrink-0', ink, className)} title={said}>
      <Icon aria-hidden className={size} />
      <span className="sr-only">{said}</span>
    </span>
  )
}
