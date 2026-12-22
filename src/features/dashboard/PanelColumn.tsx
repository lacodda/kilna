import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Plus } from 'lucide-react'
import { moved, offeredIn, panelsOf, wideOf, type Column, type Panel } from '@/lib/panels'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { ReorderIndicator, useReorder } from '@/components/ui/reorderable-list'
import { PanelPlaceContext } from '@/features/dashboard/panelFrame'
import { usePanelName } from '@/features/dashboard/usePanelName'
import { usePanels } from '@/features/dashboard/usePanels'

/**
 * The panels of one column in the order the person put them, and - while the
 * dashboard is being set up - what moves them, takes them away and brings
 * them back (v1.19).
 */
export function PanelColumn({
  column,
  editing,
  drawn,
  className,
  children,
}: {
  column: Column
  editing: boolean
  /** Whether a panel has something to draw; an empty one is drawn only while
   *  the dashboard is being set up. */
  drawn?: (id: string) => boolean
  className?: string
  children: (panel: Panel, change: (part: Partial<Panel>) => void) => ReactNode
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const { lay } = usePanels()
  const nameOf = usePanelName()
  const [said, setSaid] = useState('')
  const panels = panelsOf(config, column)
  const offered = offeredIn(config, column)
  const shown = editing ? panels : panels.filter(({ id }) => drawn?.(id) ?? true)
  // One under another while they are being moved: a drop between two panels of
  // one row would have no line to show.
  const wide = editing ? null : wideOf(shown)

  const put = (id: string, to: number) => {
    lay(column, moved(panels, id, to))
    setSaid(t('dashboard.moved', { name: nameOf(id), place: to + 1, count: panels.length }))
  }
  const order = useReorder({ order: panels.map(({ id }) => id), onMove: put, disabled: !editing })
  const change = (id: string, part: Partial<Panel>) =>
    lay(
      column,
      panels.map((panel) => (panel.id === id ? { ...panel, ...part } : panel)),
    )

  return (
    <div {...order.listProps} className={cn('relative', className)}>
      {shown.map((panel) => {
        const at = panels.indexOf(panel)
        return (
          <PanelPlaceContext
            key={panel.id}
            value={{
              wide: wide?.has(panel.id) ?? true,
              tools: editing
                ? {
                    name: nameOf(panel.id),
                    row: order.rowProps(panel.id),
                    grip: order.gripProps(panel.id),
                    dragging: order.dragging === panel.id,
                    first: at === 0,
                    last: at === panels.length - 1,
                    onStep: (by) => put(panel.id, at + by),
                    half:
                      column === 'lead'
                        ? {
                            on: panel.half,
                            onToggle: () => change(panel.id, { half: !panel.half }),
                          }
                        : undefined,
                    onRemove: () => {
                      lay(
                        column,
                        panels.filter(({ id }) => id !== panel.id),
                      )
                      setSaid(t('dashboard.removed', { name: nameOf(panel.id) }))
                    },
                  }
                : null,
            }}
          >
            {children(panel, (part) => change(panel.id, part))}
          </PanelPlaceContext>
        )
      })}
      <ReorderIndicator offset={order.slotOffset} />
      {editing && (
        <div className="col-span-2 flex shrink-0 flex-wrap items-center gap-1.5 rounded-lg border border-dashed border-line px-3 py-2.5">
          <span className="text-sm text-dim">{t(`dashboard.add.${column}`)}</span>
          {offered.length === 0 && (
            <span className="text-sm text-faint">{t('dashboard.allShown')}</span>
          )}
          {offered.map((id) => (
            <Button
              key={id}
              size="xs"
              variant="soft"
              onClick={() => {
                lay(column, [...panels, { id, view: 'tile', half: false }])
                setSaid(t('dashboard.added', { name: nameOf(id) }))
              }}
            >
              <Plus aria-hidden />
              {nameOf(id)}
            </Button>
          ))}
          <span role="status" className="sr-only">
            {said}
          </span>
        </div>
      )}
    </div>
  )
}
