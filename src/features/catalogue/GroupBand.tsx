import { ChevronRight } from 'lucide-react'
import { cn } from '@/lib/utils'
import { RowButton } from '@/components/ui/list-row'

/**
 * The heading of a block: its words and its count, pressed anywhere along it
 * to fold the block. The count stays beside the words rather than in the
 * row's end: the band is as wide as what it heads, and a table scrolled
 * sideways would part the two by a screen.
 */
export function GroupBand({
  label,
  count,
  folded,
  onToggle,
}: {
  label: string
  count: number
  folded: boolean
  onToggle: () => void
}) {
  return (
    <RowButton
      onClick={onToggle}
      aria-expanded={!folded}
      className="rounded-sm py-0.5"
      start={
        <ChevronRight
          className={cn('size-3.5 text-faint transition-transform', !folded && 'rotate-90')}
          aria-hidden
        />
      }
    >
      {/* The mockup's band: a caption and its count, on the softer ground of
          a heading within the table. */}
      <span className="caption tabular-nums">{`${label} · ${count}`}</span>
    </RowButton>
  )
}
