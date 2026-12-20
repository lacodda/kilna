import { useTranslation } from 'react-i18next'
import { Check, CheckCheck } from 'lucide-react'
import type { ScheduledRelease } from '@/lib/api/types'
import { missing, sayNeed, urgency } from '@/lib/readiness'
import { useProfile } from '@/lib/useProfile'
import { CLOSED_LOOK, closingOf, sayClosing } from '@/lib/availability'
import { cn } from '@/lib/utils'
import { NeedGlyph } from '@/components/NeedGlyph'

interface Props {
  release: Pick<ScheduledRelease, 'readiness' | 'status' | 'work_kind' | 'kind' | 'availability'>
  /** Days until the slot. */
  daysLeft: number
  /**
   * Fold to the line's width (v0.195): on a line narrower than 8rem - a month
   * day on a 1200-pixel window - the title takes the room. Ready and released
   * say nothing there (the done fill says the one, a calm day needs no mark
   * for the other), and a gap is a dot in the deadline's colour; the glyph
   * that names the gap comes back where the line is wider. Needs a
   * `@container` around it.
   */
  fold?: boolean
}

// The colour belongs to the deadline, not to the gap - the same scale as
// `ReadyMarks`, so the queue and the month say urgency in one voice.
// The width a chip's marks come back at: below it the title has the line.
const WIDE_ONLY = 'hidden @min-[8rem]:inline-flex'
const WIDE_ONLY_BLOCK = 'hidden @min-[8rem]:block'
const NARROW_ONLY = '@min-[8rem]:hidden'

const TONE: Record<ReturnType<typeof urgency>, string> = {
  calm: 'text-dim',
  soon: 'text-warn',
  urgent: 'text-bad',
}

/**
 * Readiness in one glyph, for a chip that is one line.
 *
 * `ReadyMarks` draws a glyph per gap, which is right for the queue's roomy
 * rows and was three glyphs on a chip a hundred pixels wide. Here the first
 * gap stands for all of them - a page, a gauge, a picture or a pen, the same
 * glyphs `ReadyMarks` draws - coloured by how close the day is; the whole
 * list is in the tooltip, in the hover card and in the release dialog.
 */
export function ReadyMark({ release, daysLeft, fold = false }: Props) {
  const { t } = useTranslation()
  const profile = useProfile()

  // Out, and not open to everyone since (v0.249): in the place of the two
  // ticks, and a dot where the line is too narrow for the glyph - a month is
  // where a hole in what went out is looked for.
  const closing = closingOf(release)
  if (closing !== null) {
    const { icon: Icon, ink } = CLOSED_LOOK[closing.state]
    const said = sayClosing(closing, t)
    return (
      <span className={cn('inline-flex shrink-0 items-center', ink)} title={said}>
        <Icon aria-hidden className={cn('size-3', fold && WIDE_ONLY_BLOCK)} />
        {fold && (
          <span aria-hidden className={cn('size-1.5 rounded-full bg-current', NARROW_ONLY)} />
        )}
        <span className="sr-only">{said}</span>
      </span>
    )
  }

  if (release.status === 'released') {
    return (
      <span
        className={cn('inline-flex shrink-0', fold && WIDE_ONLY)}
        title={t('calendar.released')}
      >
        <CheckCheck aria-hidden className="size-3" />
      </span>
    )
  }

  const gaps = missing(release.readiness)
  const first = gaps[0]
  if (release.readiness.ready || first === undefined) {
    return (
      <span
        className={cn('inline-flex shrink-0 text-good', fold && WIDE_ONLY)}
        title={t('calendar.ready')}
      >
        <Check aria-hidden className="size-3" />
      </span>
    )
  }

  const said = t('calendar.notReadyHint', {
    list: gaps.map((gap) => sayNeed(gap, profile.config, release, t)).join(', '),
  })

  return (
    <span className={cn('inline-flex shrink-0 items-center', TONE[urgency(daysLeft)])} title={said}>
      <NeedGlyph need={first} className={cn('size-3', fold && WIDE_ONLY_BLOCK)} />
      {fold && <span aria-hidden className={cn('size-1.5 rounded-full bg-current', NARROW_ONLY)} />}
      <span className="sr-only">{said}</span>
    </span>
  )
}
