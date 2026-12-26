import type { ProfileConfig } from '@/lib/api/types'
import { isColour, isPale } from '@/lib/colour'
import { WorkGlyph } from '@/lib/releaseIcon'
import { cn } from '@/lib/utils'

/**
 * A kind's mark: its glyph on its colour (v1.40, ADR 0210), or on a plain
 * ground where the kind names none. The colour is what tells a clip from the
 * short cut from it where the two stand in one row.
 */
export function KindTile({
  config,
  kind,
  className,
  glyph = 'size-3.5',
}: {
  config: ProfileConfig
  kind: string
  className?: string
  /** The glyph's own size. */
  glyph?: string
}) {
  const named = config.work_kinds.find((one) => one.key === kind)?.colour ?? ''
  const coloured = isColour(named)
  return (
    <span
      aria-hidden
      className={cn(
        'inline-flex shrink-0 items-center justify-center rounded-md',
        coloured
          ? ['forced-datum', isPale(named) ? 'text-black' : 'text-white']
          : 'border border-line bg-soft text-dim',
        className,
      )}
      style={coloured ? { backgroundColor: named } : undefined}
    >
      <WorkGlyph config={config} kind={kind} className={glyph} />
    </span>
  )
}
