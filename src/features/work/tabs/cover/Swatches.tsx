import type { ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { CoverSwatch, StyleBrick, StyleForm } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { cn } from '@/lib/utils'
import { byOffer, isOffered } from '@/lib/styleBrick'
import { styleTypesOf, useProfile } from '@/lib/useProfile'
import { TileButton } from '@/components/ui/tile-button'

/*
 * The colours a cover picks from - the accent, the title's own colour, a
 * ground no brick holds (v0.173) - drawn one way: rows of swatches, each the
 * colour itself, its name the tooltip.
 */

/** The dictionary's ready bricks of `form` that have a colour, starred first. */
export function useDictionaryColours(form: StyleForm): StyleBrick[] {
  const { config } = useProfile()
  const all = useQuery(queries.styleBricksMatching(null, ''))
  const types = styleTypesOf(config)
  const keys = new Set(types.filter((type) => type.form === form).map((type) => type.key))
  return (
    (all.data ?? [])
      .filter(
        (brick) =>
          keys.has(brick.type_key) && isOffered(types, brick) && brick.colours[0] !== undefined,
      )
      // The starred first (v0.132).
      .sort(byOffer(new Set()))
  )
}

/** A colour of the dictionary as a cover keeps it, the way the backend
 * copies one an idea names (`Swatch::of_brick`): with an accent's own words
 * of what it is made of (v0.207), which the prompt says while they name the
 * colour. */
export function swatchOf(brick: StyleBrick): CoverSwatch {
  const material = brick.description?.trim().match(/^ACCENT:\s*([\s\S]*\S)/)?.[1]
  return {
    name: brick.name,
    color: brick.colours[0] ?? '',
    stops: brick.colours.length > 1 ? [...brick.colours] : [],
    ...(material === undefined ? {} : { material }),
  }
}

/** Whether a kept colour is these colours: a flat one by its colour, a
 * gradient by every stop in order. */
export function isOn(colour: CoverSwatch | null, colours: readonly string[]): boolean {
  if (colour === null) return false
  const mine = colour.stops.length > 1 ? colour.stops : [colour.color]
  return (
    mine.length === colours.length &&
    mine.every((one, at) => one.toUpperCase() === colours[at]?.toUpperCase())
  )
}

/** A row of swatches under its caption. */
export function Swatches({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs text-faint">{label}</span>
      <ul aria-label={label} className="flex flex-wrap gap-1.5">
        {children}
      </ul>
    </div>
  )
}

interface SwatchProps {
  name: string
  fill: string | undefined
  on: boolean
  disabled?: boolean | undefined
  /** A ground is a square, a colour laid on the picture a circle. */
  square?: boolean
  onClick: () => void
}

export function Swatch({ name, fill, on, disabled, square = false, onClick }: SwatchProps) {
  return (
    <li>
      <TileButton
        selected={on}
        aria-pressed={on}
        aria-label={name}
        title={name}
        disabled={disabled}
        onClick={onClick}
        // In a contrast theme the chosen one is filled with the selection, so
        // the colour stands inside it rather than under it.
        className={cn(square ? 'size-6' : 'size-6 rounded-full', 'forced-colors:p-1')}
      >
        {/* The colour is the subject here, not the styling: it is the cover's
            own. */}
        <span
          aria-hidden
          className="absolute inset-0 forced-datum forced-colors:static forced-colors:size-full"
          style={{ background: fill }}
        />
      </TileButton>
    </li>
  )
}
