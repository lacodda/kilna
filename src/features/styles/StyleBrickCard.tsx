import { useEffect, useRef } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { ImageOff, Move, type LucideIcon } from 'lucide-react'
import { thumbSrc } from '@/lib/api/assets'
import type { StyleBrick, StyleBrickStatus, StyleType } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import {
  colourFill,
  isColourForm,
  isSampleForm,
  sampleGround,
  sampleStyle,
  slotsOf,
  styleName,
} from '@/lib/styleBrick'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { TileButton } from '@/components/ui/tile-button'
import { Chip } from '@/components/ui/chip'
import { BrickToggles } from '@/features/styles/BrickToggles'
import { FittedSample, sampleWords } from '@/features/styles/FittedSample'
// The typefaces the lettering samples are drawn with; the window fetches a
// file only when a sample needs it.
import '@/assets/fonts/samples.css'

/** How many references the strip across the top shows. */
const SHOWN = 3

/**
 * The status in the line's words for it: ready is done, a draft is waiting.
 *
 * `status` is a plain `string` on the backend (forward compatible with a
 * status a later build might add), so this is a lookup rather than an
 * exhaustive match — a status this build does not know draws the same tone
 * as a draft rather than failing to render.
 */
const TONE: Record<StyleBrickStatus, 'good' | 'warn' | 'soft'> = {
  ready: 'good',
  draft: 'warn',
  dropped: 'soft',
}
const toneOf = (status: string): 'good' | 'warn' | 'soft' =>
  status in TONE ? TONE[status as StyleBrickStatus] : 'warn'

/** The strip's columns, by how many pictures it holds. */
const COLUMNS = ['grid-cols-1', 'grid-cols-1', 'grid-cols-2', 'grid-cols-3'] as const

/** Where a brick came from, in the tone its line is written in. */
export const ORIGIN_TONE = {
  set: 'text-faint',
  changed: 'text-warn',
  own: 'text-info',
} as const

interface Props {
  brick: StyleBrick
  /** Its type as the profile names it; absent for a type the profile dropped. */
  type: StyleType | undefined
  /** Its type's glyph, from `styleIconOf`. */
  icon: LucideIcon
  /** It is the one open beside the dictionary. */
  open: boolean
  /** One of the channel's house bricks, named on its card. */
  house?: boolean
  onOpen: () => void
}

/**
 * One style of the dictionary: what it looks like across the top, its name
 * and where it stands, the opening of what it says, its type, family and
 * where it came from.
 *
 * The top leads, and it is drawn by what the brick is made of (its type's
 * `form`): three references - or its palette while it has none - for a
 * picture, a live sample of the typeface for lettering, its slots for a
 * dressing, the colour itself for a background. A style is recognised by
 * what it looks like long before it is recognised by its name.
 */
export function StyleBrickCard({ brick, type, icon: Icon, open, house = false, onOpen }: Props) {
  const { t } = useTranslation()
  const card = useRef<HTMLLIElement>(null)

  // The open style narrows the dictionary to a column; its card is kept in
  // view there, so the column says which one is open.
  useEffect(() => {
    if (open) card.current?.scrollIntoView({ block: 'nearest' })
  }, [open])

  const family = type?.families?.find((one) => one.key === brick.family)
  // A phrase is its own face; what the card says under it is what it means.
  const phrase = type?.form === 'phrase'
  const said = phrase ? sayLabel(brick.explanation) : (brick.description ?? '')

  return (
    <li ref={card} className="relative flex">
      {/* A card rather than a row of a list: the top, two lines of what it
          says and the chips do not fit a row's slots. */}
      <TileButton
        data-style-card
        selected={open}
        onClick={onOpen}
        className={cn('w-full rounded-lg bg-raise', brick.status === 'dropped' && 'set-aside')}
      >
        <BrickFace brick={brick} type={type} />

        <span className="flex min-w-0 flex-col gap-1.5 px-3 pt-2.5 pb-3">
          <span className="flex min-w-0 items-center gap-2">
            <span className="min-w-0 flex-1 truncate text-sm font-semibold text-text">
              {styleName(brick)}
            </span>
            <Badge variant={toneOf(brick.status)} className="shrink-0">
              {t(`styles.status.${brick.status}`)}
            </Badge>
          </span>
          {/* The opening of the description, not the author's steer: the
              steer is bookkeeping about how the description was written. */}
          {said !== '' && (
            <span className="line-clamp-2 text-sm leading-relaxed text-dim">{said}</span>
          )}
          <span className="flex flex-wrap items-center gap-1.5">
            <Chip>
              <Icon aria-hidden className="size-3" />
              {type === undefined ? brick.type_key : sayLabel(type.label)}
            </Chip>
            {family !== undefined && <Chip variant="soft">{sayLabel(family.label)}</Chip>}
            {house && <Chip variant="accent">{t('styles.house')}</Chip>}
            {brick.description === null ? (
              <Chip variant="dashed">{t('styles.notDescribed')}</Chip>
            ) : (
              brick.reference_count > 0 && (
                <Chip>{t('styles.references', { count: brick.reference_count })}</Chip>
              )
            )}
          </span>
          <span className={cn('font-mono text-xs', ORIGIN_TONE[brick.origin])}>
            {t(`styles.origin.${brick.origin}`)}
          </span>
        </span>
      </TileButton>
      {/* Over the card's top, beside it rather than in it: a button inside
          the card's own button would be no button at all. */}
      <BrickToggles
        brick={brick}
        className="absolute top-1.5 right-1.5 rounded-md bg-raise px-1 py-0.5 shadow-lift"
      />
    </li>
  )
}

/**
 * What a brick looks like, by what it is made of: the top of its card, and
 * the face the cover constructor shows it by. `className` sets its height
 * where the card's would not fit - a square beside a name, a tile in a list.
 * `title` is what a lettering's sample is written in, where it is chosen for
 * a publication (v1.6).
 */
export function BrickFace({
  brick,
  type,
  title,
  className,
}: {
  brick: StyleBrick
  type: StyleType | undefined
  title?: string
  className?: string
}) {
  const { t } = useTranslation()
  const form = type?.form ?? 'picture'

  // Only for a style that has any: a query per empty card would be a query
  // per card on a fresh dictionary.
  const references = useQuery({
    ...queries.styleReferences(brick.id),
    enabled: brick.reference_count > 0,
  })

  if (isSampleForm(form)) {
    return (
      <span
        className={cn(
          'flex h-18.5 items-center justify-center overflow-hidden px-2 text-2xl whitespace-nowrap',
          className,
        )}
        style={sampleGround(brick.colours)}
      >
        {title === undefined || title.trim() === '' ? (
          <span style={sampleStyle(brick.sample)}>{t('styles.sampleWord')}</span>
        ) : (
          <FittedSample words={sampleWords(title)} css={brick.sample} />
        )}
      </span>
    )
  }
  if (isColourForm(form)) {
    const fill = colourFill(brick.colours)
    return fill === undefined ? (
      <Empty className={className} />
    ) : (
      // The colour is the subject here, not the styling: it is the brick's
      // own - one, or the gradient its colours make.
      <span className={cn('block h-18.5 forced-datum', className)} style={{ background: fill }} />
    )
  }
  if (form === 'rules') {
    // What it comes to, in a line for the person choosing it (v1.40); the
    // rules themselves stand under its name.
    const short = sayLabel(brick.explanation)
    return short === '' ? (
      <Empty className={className} />
    ) : (
      <span
        className={cn(
          'flex h-18.5 items-center justify-center overflow-hidden bg-soft px-3 text-center text-sm text-text',
          className,
        )}
      >
        <span className="line-clamp-2">{short}</span>
      </span>
    )
  }
  if (form === 'phrase') {
    // The words the generator reads, set as they will be written.
    return brick.description === null ? (
      <Empty className={className} />
    ) : (
      <span
        className={cn(
          'flex h-18.5 items-center justify-center overflow-hidden bg-soft px-3 text-center font-mono text-sm text-text',
          className,
        )}
      >
        <span className="line-clamp-2">{brick.description}</span>
      </span>
    )
  }
  if (form === 'dressing') {
    const slots = slotsOf(brick.description ?? '')
    return (
      <span
        className={cn(
          'flex h-18.5 flex-wrap content-center items-center justify-center gap-1 overflow-hidden bg-soft px-3',
          className,
        )}
      >
        {slots.length === 0 ? (
          <span className="text-xs text-faint">{t('styles.noSlots')}</span>
        ) : (
          slots.map((slot) => (
            <span key={slot} className="rounded-sm bg-info-soft px-1.5 font-mono text-xs text-info">
              {`{${slot}}`}
            </span>
          ))
        )}
      </span>
    )
  }

  if (form === 'framing') {
    // A saved frame (v0.173) is shown by what it sets: its layout, where
    // the title goes and at what depth. The constructor draws its scheme.
    const framing = brick.framing ?? null
    return framing === null ? (
      <Empty className={className} />
    ) : (
      <span
        className={cn(
          'flex h-18.5 flex-col items-center justify-center gap-0.5 overflow-hidden bg-soft px-3 text-center',
          className,
        )}
      >
        <span className="text-sm font-semibold text-text">
          {t(`cover.layout.${framing.layout}`)}
        </span>
        <span className="text-xs text-dim">
          {t(`cover.place.${framing.place}`)} · {t(`cover.depth.${framing.depth}`)}
        </span>
      </span>
    )
  }
  const slots = Math.min(brick.reference_count, SHOWN)
  if (slots === 0 && form === 'motion') {
    // A movement with no preview yet is shown by what it says moves.
    return brick.description === null ? (
      <Empty className={className} />
    ) : (
      <span
        className={cn(
          'flex h-18.5 items-center gap-2 overflow-hidden bg-soft px-3 text-sm text-dim',
          className,
        )}
      >
        <Move aria-hidden className="size-4 shrink-0 text-faint" />
        <span className="line-clamp-2">{brick.description.replace(/^MOTION:\s*/, '')}</span>
      </span>
    )
  }
  if (slots === 0) {
    // No pictures yet: the palette it is described by, when it has one.
    return brick.colours.length === 0 ? (
      <Empty className={className} />
    ) : (
      <span className={cn('flex h-18.5 forced-datum', className)}>
        {brick.colours.map((colour, index) => (
          <span key={index} className="flex-1" style={{ background: colour }} />
        ))}
      </span>
    )
  }
  const shown = (references.data ?? []).slice(0, SHOWN)
  return (
    // The row holds to the strip's height: one left to its pictures is as
    // tall as the tallest of them, and they lay over the name below.
    <span className={cn('grid h-18.5 grid-rows-1 gap-px bg-line', COLUMNS[slots], className)}>
      {Array.from({ length: slots }, (_, slot) => {
        const asset = shown[slot]
        // A slot waits in the ground colour while its picture loads, so the
        // strip does not reflow as they arrive.
        return asset === undefined ? (
          <span key={slot} className="bg-soft" />
        ) : (
          <img
            key={asset.id}
            src={thumbSrc(asset.path, 320)}
            alt=""
            className="size-full min-h-0 min-w-0 object-cover"
            draggable={false}
          />
        )
      })}
    </span>
  )
}

function Empty({ className }: { className?: string }) {
  return (
    <span className={cn('flex h-18.5 items-center justify-center bg-soft', className)}>
      <ImageOff aria-hidden className="size-5 text-faint" />
    </span>
  )
}
