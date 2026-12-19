import { createPortal } from 'react-dom'
import type { ScheduledRelease } from '@/lib/api/types'
import type { Dragging } from '@/lib/useChipDrag'
import { ReleaseLine } from '@/features/calendar/ReleaseLine'

/** Within the line's height, so the pointer is on it. */
const LINE = 18

interface Props {
  dragging: Dragging
  slot: ScheduledRelease
  now: string
}

/**
 * The line that follows the pointer: the release's own `ReleaseLine`.
 *
 * A real one, drawn by React rather than a bitmap the browser snapshots: it
 * keeps the work's colour, its marks and its title, and it can be styled while
 * it travels. Fixed to the viewport, so no ancestor's overflow can clip it -
 * the days clip their chips now, and the queue it may be carried to is beside
 * the month rather than inside it.
 */
export function CarriedChip({ dragging, slot, now }: Props) {
  return createPortal(
    <div
      // Above the overlays it may pass under; the scale is dowel's, not a
      // number picked here. Lifted onto the panel's ground, since the chip's
      // soft fill alone would let every day it crosses show through.
      className="pointer-events-none fixed rounded-sm bg-raise shadow-float [z-index:var(--z-overlay)]"
      style={{
        left: dragging.ghost.left,
        // A week's card is taller than the line it is carried as: the line
        // stays under the pointer wherever the card was taken by.
        top: Math.max(dragging.ghost.top, dragging.pointer.y - LINE),
        width: dragging.size.width,
      }}
    >
      <ReleaseLine
        slot={slot}
        date={slot.scheduled_at ?? now}
        now={now}
        dragging={false}
        onGrab={() => {}}
        onOpen={() => {}}
        carried
      />
    </div>,
    document.body,
  )
}
