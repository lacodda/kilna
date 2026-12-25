import { useTranslation } from 'react-i18next'
import type { Mark, MarkColour } from '@/lib/api/types'
import { markIconOf } from '@/lib/markIcon'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { AvatarGroup, type AvatarTone } from '@/components/ui/avatar'

interface Props {
  /** The marks raised on a work, in the profile's order. */
  marks: readonly Mark[]
  className?: string
}

/** A mark's tile in the hue its profile named; plain wears the avatar's own. */
const TONE: Record<MarkColour, AvatarTone> = {
  plain: 'neutral',
  accent: 'accent',
  good: 'good',
  warn: 'warn',
  bad: 'bad',
  info: 'info',
}

/**
 * A work's marks as a row of small round tiles, each its icon, its name on
 * hover (v0.90.1).
 *
 * The marks were badges with their words until then - "The good one",
 * "Working on it" - and two of them took a catalogue column as wide as a
 * title. The words are the profile's and the icon already says which mark it
 * is to the person who chose it, so the row keeps the icon and the hue and
 * gives the word to the tooltip and to a screen reader: each tile is an image
 * named by its mark.
 *
 * dowel's `AvatarGroup` since v0.172: until dowel-ui 1.2 the group took only
 * people, so the row was drawn by hand from `Avatar`, with a ring the colour
 * of the ground it stood on. The group's notch is transparent, so a row on a
 * raised surface, a hovered row and a picked one all show through it. Every
 * mark is shown: a work has few, and a count would hide which ones.
 */
export function MarkAvatars({ marks, className }: Props) {
  const { t } = useTranslation()
  if (marks.length === 0) return null

  return (
    <AvatarGroup
      size="xs"
      max={marks.length}
      label={t('catalogue.column.marks')}
      // A layer of its own: the tiles are stacked by z-index, and without one
      // they rose over the catalogue's held title when it was scrolled sideways.
      className={cn('isolate inline-flex', className)}
      people={marks.map((mark) => {
        const Icon = markIconOf(mark)
        return {
          name: sayLabel(mark.label),
          tone: TONE[mark.colour ?? 'plain'],
          fallback: <Icon aria-hidden />,
        }
      })}
    />
  )
}
