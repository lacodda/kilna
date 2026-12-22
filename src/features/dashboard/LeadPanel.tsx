import { useId, type ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { panelVariants, SectionLabel } from '@/components/ui/panel'
import { PanelButtons, PanelGrip } from '@/features/dashboard/PanelTools'
import { usePanelPlace } from '@/features/dashboard/panelFrame'

/**
 * A panel of the lead column: a glyph, a caption, how many, and the thing
 * itself (v1.18). One shape for the week and for each kind of work in hand,
 * so the column reads as a stack of alike things.
 */
export function LeadPanel({
  icon,
  title,
  count,
  aside,
  children,
}: {
  icon: ReactNode
  title: string
  count: ReactNode
  /** What stands at the other end of the caption: how the works are drawn. */
  aside?: ReactNode
  children: ReactNode
}) {
  const caption = useId()
  const { wide, tools } = usePanelPlace()
  return (
    <section
      aria-labelledby={caption}
      {...tools?.row}
      className={cn(
        panelVariants(),
        '@container flex min-w-0 shrink-0 flex-col gap-2 p-3',
        wide && 'col-span-2',
        tools !== null && 'border-dashed border-accent',
        tools?.dragging === true && 'opacity-40',
      )}
    >
      <div className="flex min-w-0 items-center gap-2">
        {tools !== null && <PanelGrip tools={tools} />}
        <SectionLabel className="min-w-0 flex-1">
          {icon}
          <span id={caption} className="min-w-0 truncate">
            {title}
          </span>
          <span className="shrink-0 font-mono text-xs tracking-normal text-dim normal-case">
            {count}
          </span>
        </SectionLabel>
        {aside}
        {tools !== null && <PanelButtons tools={tools} />}
      </div>
      {children}
    </section>
  )
}
