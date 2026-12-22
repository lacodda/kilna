import { thumbSrc } from '@/lib/api/assets'
import { cn } from '@/lib/utils'

/** A card's portrait in its node on a map (v1.21), in place of its kind's
 *  glyph, inside the ring that says the kind. */
export function NodeFace({
  portrait,
  x,
  y,
  radius,
  quiet = false,
}: {
  portrait: string
  x: number
  y: number
  radius: number
  /** Not what is being looked for. */
  quiet?: boolean
}) {
  return (
    <image
      href={thumbSrc(portrait, 72)}
      x={x - radius}
      y={y - radius}
      width={radius * 2}
      height={radius * 2}
      // The top of the picture: a portrait has its face there.
      preserveAspectRatio="xMidYMin slice"
      className={cn(
        'pointer-events-none [clip-path:circle(calc(50%-1.5px))]',
        quiet && 'grayscale',
      )}
    />
  )
}
