import { useTranslation } from 'react-i18next'
import { ChevronDown, ChevronUp } from 'lucide-react'
import type { RepeatGroup, TextCheck } from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { REPEAT_TINTS } from '@/features/work/tabs/versions/metrics'

/** A repeated word being walked through, and at which of its places. */
export interface Walk {
  stem: string
  place: number
}

/** Where the word stands in the text, in order. */
export function placesOf(check: TextCheck, stem: string): { start: number; end: number }[] {
  const group = check.repeats.findIndex((one) => one.stem === stem)
  return check.marks.filter((mark) => mark.repeat === group)
}

interface Props {
  check: TextCheck
  walk: Walk | null
  /** To a place of a word. */
  onWalk: (walk: Walk | null) => void
}

/**
 * The words a text leans on, in the tint each is marked with (v1.38). A press
 * goes to the first place of one, and the arrows through the rest: a chip that
 * said "×4" left the reader to find the four.
 */
export function RepeatStrip({ check, walk, onWalk }: Props) {
  const { t } = useTranslation()
  const walked = walk === null ? undefined : check.repeats.find((one) => one.stem === walk.stem)
  const places = walked === undefined ? [] : placesOf(check, walked.stem)
  const step = (group: RepeatGroup, by: number) => {
    const count = placesOf(check, group.stem).length
    if (count === 0) return
    const at = walk?.stem === group.stem ? walk.place + by : 0
    onWalk({ stem: group.stem, place: (at + count) % count })
  }

  return (
    <div className="flex flex-wrap items-center gap-1.5 border-b border-line px-3 py-1.5 text-xs text-dim">
      {check.repeats.map((group, index) => {
        const here = walk?.stem === group.stem
        return (
          <Button
            key={group.stem}
            variant="ghost"
            size="xs"
            aria-pressed={here}
            title={t('versions.repeatHint', { word: group.word })}
            className={cn(`repeat-${index % REPEAT_TINTS}`, here && 'outline outline-line-2')}
            onClick={() => (here ? onWalk(null) : step(group, 0))}
          >
            {group.word} ×{group.count}
          </Button>
        )
      })}
      {walk !== null && walked !== undefined && places.length > 0 && (
        <span className="ml-1 inline-flex items-center gap-0.5">
          <Button
            variant="icon"
            size="icon-xs"
            title={t('versions.previousPlace')}
            aria-label={t('versions.previousPlace')}
            onClick={() => step(walked, -1)}
          >
            <ChevronUp aria-hidden />
          </Button>
          <span className="font-mono tabular-nums">
            {t('versions.placeOf', {
              place: Math.min(walk.place, places.length - 1) + 1,
              count: places.length,
            })}
          </span>
          <Button
            variant="icon"
            size="icon-xs"
            title={t('versions.nextPlace')}
            aria-label={t('versions.nextPlace')}
            onClick={() => step(walked, 1)}
          >
            <ChevronDown aria-hidden />
          </Button>
        </span>
      )}
    </div>
  )
}
