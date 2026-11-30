import { useState, type CSSProperties, type HTMLAttributes, type ImgHTMLAttributes, type ReactNode } from 'react'
import { cva, type VariantProps } from 'class-variance-authority'
import { cn } from 'dowel-ui'
import { Tooltip, TooltipPopup, TooltipTrigger } from './tooltip'

/*
 * Avatar and AvatarGroup.
 *
 * A person, in the space of a word. Every screen that lists people needs one,
 * and the three things that go wrong with it are always the same:
 *
 * - **The picture fails to load** and a broken-image glyph appears where a
 *   face was. The fallback is not a nicety; it is the state this component
 *   spends most of its life in, because half the people in any list have no
 *   picture at all.
 * - **The initials are cut from the wrong end.** Splitting a name on spaces
 *   and taking the first letter of each part is the version everyone writes,
 *   and it turns a one-word name into one letter, a hyphenated surname into
 *   three, and a name in a script without spaces into whatever fell out.
 * - **It is announced twice.** A picture with the person's name as `alt`, next
 *   to the person's name as text, reads the name twice to a screen reader.
 *
 * So the picture is `alt=""` and the name lives in the container's label; the
 * initials are computed by a rule that says what it does; and the fallback is
 * the default rather than the exception.
 *
 * What it does not do is choose a colour from the name. A hash of a string
 * into a hue looks charming on a design page and produces, in a real list,
 * colours that collide with the status vocabulary - a face is not `--bad` -
 * and that differ between products for the same person. The ground is the
 * neutral `--soft` unless the caller says otherwise, and identity comes from
 * the picture or the letters.
 *
 * What the caller may say is a `tone`, for a thing rather than a face: a mark
 * on a work in the hue its profile named - accent, good, warn, bad, info -
 * with an icon for `fallback`. It is chosen, never computed from the name, so
 * it means what the palette means everywhere else.
 */

export const avatarVariants = cva(
  'relative inline-flex shrink-0 items-center justify-center overflow-hidden font-medium select-none',
  {
    variants: {
      /* The soft ground of each role and its ink, the pairs Badge and Alert
       * wear - so a tile toned `warn` reads as the warn of everything else. */
      tone: {
        neutral: 'bg-soft text-dim',
        accent: 'bg-accent-soft text-accent',
        good: 'bg-good-soft text-good',
        warn: 'bg-warn-soft text-warn',
        bad: 'bg-bad-soft text-bad',
        info: 'bg-info-soft text-info',
      },
      /* Each size also sizes an icon given as `fallback`, and only one with no
       * size of its own - Button's rule, for Button's reason: lucide draws at
       * its own 24px, which is wider than the 20px tile it stands in. */
      size: {
        xs: 'size-5 text-2xs [&_svg:not([class*=size-])]:size-3',
        sm: 'size-6 text-2xs [&_svg:not([class*=size-])]:size-3.5',
        md: 'size-8 text-xs [&_svg:not([class*=size-])]:size-4',
        lg: 'size-10 text-sm [&_svg:not([class*=size-])]:size-5',
        xl: 'size-14 text-lg [&_svg:not([class*=size-])]:size-7',
      },
      shape: {
        circle: 'rounded-full',
        /* For a thing rather than a person - a project, a repository. Square
         * is how every other tool says "this is not a face", and borrowing
         * that saves the product a caption. */
        square: 'rounded-md',
      },
    },
    defaultVariants: { tone: 'neutral', size: 'md', shape: 'circle' },
  },
)

/**
 * The letters shown when there is no picture.
 *
 * Exported because it is the part a product is most likely to want on its own -
 * in a mention, in a chart legend - and because a rule you can call is a rule
 * you can test.
 *
 * What it does, and why:
 *
 * - Words are what remain after whitespace; punctuation between them (a
 *   hyphenated surname, an initial with a dot) does not make a new word, so
 *   `Anne-Marie Dubois` is `AD` and not `AMD`.
 * - Two letters when there are two or more words, taken from the first and the
 *   *last* - the last word is the family name in most of the line's languages,
 *   and a middle name has no business on the tile.
 * - Two letters from a single word, because one letter on its own is a smaller
 *   difference between two people than the tile is wide.
 * - Case is raised at the end, once, so a name in a script without case comes
 *   through unchanged rather than mangled.
 *
 * Uses the string iterator rather than `charAt`: a name may begin with an
 * emoji or a character outside the basic plane, and taking half of a surrogate
 * pair puts a replacement glyph on the tile.
 */
export function initialsOf(name: string, count = 2): string {
  const words = name.trim().split(/\s+/).filter(Boolean)
  const first = words[0]
  const last = words[words.length - 1]
  if (first === undefined || last === undefined) return ''

  const firstOf = (word: string) => [...word][0] ?? ''

  const letters =
    words.length === 1 ? [...first].slice(0, count) : [firstOf(first), firstOf(last)].slice(0, count)

  return letters.join('').toLocaleUpperCase()
}

export interface AvatarProps
  extends Omit<HTMLAttributes<HTMLSpanElement>, 'children'>,
    VariantProps<typeof avatarVariants> {
  /** Who or what this stands for. Always required: it is the name a reader who
   * does not see the picture gets, and the source of the initials. */
  name: string
  /** The picture. Absent, or failing to load, falls back to the initials. */
  src?: string
  /** Anything to draw instead of the initials when there is no picture - an
   * icon for a thing that is not a person. */
  fallback?: ReactNode
  /** Passed to the `<img>`, for `loading` or `referrerPolicy`. */
  imgProps?: Omit<ImgHTMLAttributes<HTMLImageElement>, 'src' | 'alt' | 'onError'>
}

/** A role of the palette, for a tile that stands for a thing. */
export type AvatarTone = NonNullable<VariantProps<typeof avatarVariants>['tone']>

export function Avatar({
  name,
  src,
  fallback,
  tone,
  size,
  shape,
  imgProps,
  className,
  ...props
}: AvatarProps) {
  // A picture that 404s is the common case, not the odd one: profile hosts
  // expire links. Without this the tile shows a browser's broken-image glyph,
  // which is worse than the initials it was covering.
  const [failed, setFailed] = useState(false)
  const showImage = Boolean(src) && !failed

  return (
    <span
      className={cn(avatarVariants({ tone, size, shape }), className)}
      // The tile as a whole is the picture of the person. The `<img>` inside
      // carries `alt=""` so the name is announced once, from here.
      role="img"
      aria-label={name}
      {...props}
    >
      {showImage ? (
        <img
          {...imgProps}
          src={src}
          alt=""
          onError={() => setFailed(true)}
          className={cn('size-full object-cover', imgProps?.className)}
        />
      ) : (
        (fallback ?? initialsOf(name))
      )}
    </span>
  )
}

/** One tile of a group: a person, or a thing - a mark, a label, a project. */
export interface AvatarGroupItem {
  /** Who or what it is: the tile's name for a reader, its tooltip, and the
   * source of the initials. */
  name: string
  /** The picture. */
  src?: string
  /** What to draw instead of the initials - an icon, for a thing. */
  fallback?: ReactNode
  /** The palette's role for the tile's ground, for a thing whose hue means
   * something. A face keeps the neutral one. */
  tone?: AvatarTone
}

export interface AvatarGroupProps extends HTMLAttributes<HTMLDivElement> {
  /** How many tiles to show before the rest become a count. */
  max?: number
  /** The tiles - people, or things. Given as data rather than as children,
   * because the group has to know how many there are to say how many are
   * hidden. */
  people: AvatarGroupItem[]
  /** The size of every tile in the row, the count included. */
  size?: AvatarProps['size']
  /** What the whole row is called, for a screen reader - "Assignees", in the
   * product's word. */
  label?: string
}

/**
 * Each size's tile in spacing steps - its `size-*` above - and how far it
 * tucks under the one before it, with the class that says so.
 *
 * The overlap is about a quarter of the tile. It was 8px at every size, which
 * left a 20px tile half hidden: fine for initials, but an icon - a mark - was
 * cut through its middle, and kilna drew its marks with 6px by hand.
 */
const TILES = {
  xs: { steps: 5, overlap: 1.5, tuck: '-ml-1.5' },
  sm: { steps: 6, overlap: 1.5, tuck: '-ml-1.5' },
  md: { steps: 8, overlap: 2, tuck: '-ml-2' },
  lg: { steps: 10, overlap: 2.5, tuck: '-ml-2.5' },
  xl: { steps: 14, overlap: 3.5, tuck: '-ml-3.5' },
} as const

/**
 * The notch a tile cuts out of itself where the tile before it overlaps, with
 * a gap of 2px around that tile's edge.
 *
 * This used to be a ring in the page's colour - `ring-2 ring-bg` - which cut
 * a clean edge only on the page's own ground. In a table row, a card's header,
 * a row under the pointer or a picked one, the ring was a band of the wrong
 * colour around every tile: kilna drew its marks by hand to pass `ring-raise`,
 * and a row that changed colour on hover had no ring that matched at all. A
 * notch is transparent, so whatever is under the row shows through it, on
 * every ground, without anybody naming the ground.
 *
 * The centre of the tile in front is `overlap - tile / 2` from this tile's
 * left edge, on its middle line; everything within its radius plus the gap is
 * cut away. Spelled in spacing steps, as the sizes are, so it stays exact at
 * any root font size. The mask colour is only its opacity: opaque keeps.
 */
function notch(size: keyof typeof TILES): CSSProperties {
  const { steps, overlap } = TILES[size]
  const centre = `calc(var(--spacing) * ${overlap - steps / 2})`
  const edge = `calc(var(--spacing) * ${steps / 2} + 2px)`
  const mask = `radial-gradient(circle at ${centre} 50%, transparent ${edge}, black calc(${edge} + 0.5px))`
  return { maskImage: mask, WebkitMaskImage: mask }
}

/**
 * A row of faces - or of things - overlapping, with a count for the rest.
 *
 * The overlap is what makes this a group rather than a list: it says "these
 * belong to one thing" in less width than the names would take. The order is
 * the caller's, and the first tile is on top - the eye reads left to right and
 * the leftmost should be the whole one.
 *
 * Each tile says its name on hover and focus, in a tooltip: initials are not a
 * name, and an icon is not a word - a row of a work's marks as icons is only
 * readable to the person who chose them. The name is also the tile's own
 * label, which is what a reader hears; the tooltip is the sighted half of it.
 *
 * The count tile is not an avatar. It has no name behind it, so it is not
 * `role="img"` and gets no label of its own; the group's label covers the row,
 * and `+3` is read as the text it is.
 */
export function AvatarGroup({
  people,
  max = 4,
  size = 'sm',
  label,
  className,
  ...props
}: AvatarGroupProps) {
  const shown = people.slice(0, Math.max(0, max))
  const hidden = people.length - shown.length
  const tile = size ?? 'sm'

  return (
    <div
      className={cn('flex items-center', className)}
      role={label ? 'group' : undefined}
      aria-label={label}
      {...props}
    >
      {shown.map((item, index) => (
        <Tooltip key={`${item.name}-${index}`}>
          <TooltipTrigger
            render={
              <Avatar
                name={item.name}
                src={item.src}
                fallback={item.fallback}
                tone={item.tone}
                size={size}
                // The stack runs the other way from the DOM: later siblings
                // paint on top by default, which would put the last tile over
                // the first. The eye reads left to right and expects the
                // leftmost tile whole, so the order is reversed explicitly.
                // Every tile but the first tucks under the one before it and
                // cuts its notch; the first has nothing in front of it.
                style={{ zIndex: shown.length - index, ...(index > 0 ? notch(tile) : undefined) }}
                className={cn('relative', index > 0 && TILES[tile].tuck)}
              />
            }
          />
          <TooltipPopup>{item.name}</TooltipPopup>
        </Tooltip>
      ))}
      {hidden > 0 && (
        <span
          className={cn(avatarVariants({ size, shape: 'circle' }), 'relative', shown.length > 0 && TILES[tile].tuck)}
          // Behind every tile, at the end of the row.
          style={{ zIndex: 0, ...(shown.length > 0 ? notch(tile) : undefined) }}
        >
          +{hidden}
        </span>
      )}
    </div>
  )
}
