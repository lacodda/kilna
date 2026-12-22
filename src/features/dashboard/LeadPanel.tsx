import { useId, type ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { panelVariants, SectionLabel } from '@/components/ui/panel'

/**
 * A panel of the lead column: a glyph, a caption, how many, and the thing
 * itself (v1.18). One shape for the week and for each kind of work in hand,
 * so the column reads as a stack of alike things.
 */
export function LeadPanel({
  icon,
  title,
  count,
  children,
}: {
  icon: ReactNode
  title: string
  count: ReactNode
  children: ReactNode
}) {
  const caption = useId()
  return (
    <section
      aria-labelledby={caption}
      className={cn(panelVariants(), 'flex shrink-0 flex-col gap-2 p-3')}
    >
      <SectionLabel>
        {icon}
        <span id={caption}>{title}</span>
        <span className="font-mono text-xs tracking-normal text-dim normal-case">{count}</span>
      </SectionLabel>
      {children}
    </section>
  )
}
