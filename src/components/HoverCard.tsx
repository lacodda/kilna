import type { ReactElement, ReactNode } from 'react'
import { PreviewCard, PreviewCardPopup, PreviewCardTrigger } from '@/components/ui/preview-card'

/** One line of the card: what is said of the thing, and what it is. */
export interface HoverFact {
  label: string
  value: ReactNode
  /** On the value: its ink, or the font of a number. */
  className?: string
}

interface Props {
  /** What the pointer rests on: a chip, a link, a button. */
  trigger: ReactElement
  title: string
  /** Under the title, small: the kind of thing it is. */
  note?: ReactNode
  /** Large, over the title. */
  picture?: ReactNode
  /** What it says in words, between the title and the facts. */
  text?: ReactNode
  facts?: readonly HoverFact[]
  align?: 'start' | 'center' | 'end'
  /** Under the facts: a link worth reaching for. */
  children?: ReactNode
}

/**
 * The card that says the whole of a thing too small to say it on its face: a
 * release on its day, a work of the family by its cover, an idea on the
 * shortlist (v1.4). The calendar's, and the only one: three screens drew
 * three.
 *
 * It is not reachable by touch and not announced by a screen reader, so it
 * may only ever be a shortcut - never the one place a fact lives.
 */
export function HoverCard({
  trigger,
  title,
  note,
  picture,
  text,
  facts = [],
  align,
  children,
}: Props) {
  return (
    <PreviewCard>
      <PreviewCardTrigger render={trigger} />
      <PreviewCardPopup size="sm" align={align} className="p-3">
        {picture !== undefined && <div className="mb-2 flex justify-center">{picture}</div>}
        <p className="text-sm leading-tight font-semibold">{title}</p>
        {note !== undefined && (
          <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs text-dim">{note}</div>
        )}
        {text !== undefined && <div className="mt-1.5 text-xs text-dim">{text}</div>}
        {facts.length > 0 && (
          <dl className="mt-2 flex flex-col gap-1 text-xs">
            {facts.map((fact) => (
              <div key={fact.label} className="flex justify-between gap-3">
                <dt className="shrink-0 text-faint">{fact.label}</dt>
                <dd className={fact.className ?? 'text-right'}>{fact.value}</dd>
              </div>
            ))}
          </dl>
        )}
        {children}
      </PreviewCardPopup>
    </PreviewCard>
  )
}
