import { createContext, use, type HTMLAttributes } from 'react'
import type { Reorder } from '@/components/ui/reorderable-list'

/** What a panel is moved, sized and taken away by, while the dashboard is
 *  being set up. */
export interface PanelTools {
  /** What the panel is called, for the names of its buttons. */
  name: string
  row: ReturnType<Reorder<string>['rowProps']>
  grip: HTMLAttributes<HTMLElement>
  dragging: boolean
  first: boolean
  last: boolean
  onStep: (by: -1 | 1) => void
  /** Half the width or the whole; absent in the side column, which has one. */
  half?: { on: boolean; onToggle: () => void }
  onRemove: () => void
}

/** Where a panel stands, handed down by its column rather than through every
 *  panel's props: ten widgets draw their own frame and none of them has a
 *  reason to know they can be dragged. */
export interface PanelPlace {
  /** The column's whole width. */
  wide: boolean
  tools: PanelTools | null
}

export const PanelPlaceContext = createContext<PanelPlace>({ wide: true, tools: null })

export const usePanelPlace = (): PanelPlace => use(PanelPlaceContext)
