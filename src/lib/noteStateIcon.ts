import { Archive, CircleCheck, CircleX, Sprout, type LucideIcon } from 'lucide-react'
import type { NoteState } from '@/lib/api/types'

/** The glyph a note's state is offered under in a menu. */
export const NOTE_STATE_ICON: Readonly<Record<NoteState, LucideIcon>> = {
  fresh: Sprout,
  used: CircleCheck,
  parked: Archive,
  dropped: CircleX,
}
