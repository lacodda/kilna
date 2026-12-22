import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { X } from 'lucide-react'
import type { StyleBrick, StyleForm } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { fillsPlace } from '@/lib/layers'
import { isOffered, styleName } from '@/lib/styleBrick'
import { styleTypesOf, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { BrickFace } from '@/features/styles/StyleBrickCard'
import { StyleChooser } from '@/features/styles/StyleChooser'

interface Props {
  /** What the place is called: "Style of the picture", "Typography". */
  label: string
  /** What a brick in this place is made of. */
  form: StyleForm
  /** The one type the place takes - a layer takes the type of its own name
   *  (v0.135) - rather than every type of the form. */
  typeKey?: string
  brickId: string | null
  /** Say the place's own name with it, where several stand in a column: above
   *  a chosen brick, in the line of an empty place. */
  named?: boolean
  /** The publication's title: the samples are written in it. */
  title?: string
  /** The channel's house styles, offered first. */
  houseStyles: readonly string[]
  disabled?: boolean
  onChange: (brickId: string | null) => void
}

/**
 * One place of the cover the style dictionary fills: the brick in it, and the
 * window it is changed in (v1.6).
 *
 * The place asks for a form, not a type (ADR 0048): the application knows
 * that the picture's style is made of pictures and the title of a lettering,
 * never which of the craft's words those are. So it is offered every ready
 * brick of every type of that form - a character is not offered, its cards
 * stand in for it - with the channel's house styles first.
 *
 * A layer's type is the one kind of type the application does know by its
 * key, and it is no part of a form's list (v0.266): a light, a look, a lens
 * are drawn as pictures, and the picture's style offered all of them beside
 * the image styles. They are offered in the layer of their own name only.
 */
export function BrickPick({
  label,
  form,
  typeKey,
  brickId,
  named = false,
  title,
  houseStyles,
  disabled,
  onChange,
}: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const [open, setOpen] = useState(false)
  const all = useQuery(queries.styleBricksMatching(null, ''))

  const types = useMemo(
    () =>
      styleTypesOf(config).filter(
        (type) =>
          (typeKey === undefined ? fillsPlace(type, form) : type.key === typeKey) &&
          (type.retired === undefined || type.retired === null) &&
          (type.canon_kind === undefined || type.canon_kind === null),
      ),
    [config, form, typeKey],
  )
  const typeOf = (brick: StyleBrick) => types.find((type) => type.key === brick.type_key)
  const chosen = (all.data ?? []).find((brick) => brick.id === brickId)
  const offered = (all.data ?? []).filter(
    (brick) => isOffered(types, brick) && typeOf(brick) !== undefined,
  )

  return (
    <div className="flex flex-col gap-1">
      {named && chosen !== undefined && <span className="caption">{label}</span>}
      {/* A place with nothing in it is a line, not a card: eight layers
          nobody picked were 721 px of "Not chosen" (v0.234). */}
      <div
        className={cn(
          'flex min-w-0 items-center gap-2.5',
          chosen === undefined ? 'min-h-7 pl-1.5' : 'rounded-lg border border-line bg-raise p-1.5',
        )}
      >
        {chosen !== undefined && (
          <BrickFace
            brick={chosen}
            type={
              typeOf(chosen) ?? styleTypesOf(config).find((type) => type.key === chosen.type_key)
            }
            className="size-10 shrink-0 overflow-hidden rounded-md px-0 text-sm"
          />
        )}
        {named && chosen === undefined && (
          <span className="caption min-w-0 flex-1 truncate">{label}</span>
        )}
        <span
          className={cn(
            'flex min-w-0 flex-col',
            named && chosen === undefined ? 'shrink-0' : 'flex-1',
          )}
        >
          <b
            className={cn(
              'truncate text-sm',
              chosen === undefined ? 'font-normal text-faint' : 'font-semibold',
            )}
          >
            {chosen === undefined
              ? brickId === null
                ? t('cover.brick.none')
                : t('cover.brick.gone')
              : styleName(chosen)}
          </b>
          {chosen !== undefined && (
            <span className="truncate text-xs text-faint">
              {chosen.when_to_use ?? chosen.description ?? ''}
            </span>
          )}
        </span>
        <Button
          size="xs"
          disabled={disabled === true || all.data === undefined}
          aria-haspopup="dialog"
          aria-label={t('cover.brick.change', { place: label })}
          onClick={() => setOpen(true)}
        >
          {brickId === null ? t('cover.brick.choose') : t('cover.brick.swap')}
        </Button>
        <StyleChooser
          open={open}
          onOpenChange={setOpen}
          label={label}
          title={title}
          bricks={offered}
          types={types}
          chosen={brickId}
          house={houseStyles}
          onPick={onChange}
        />
        {brickId !== null && (
          <Button
            variant="icon"
            size="icon-sm"
            disabled={disabled}
            aria-label={t('cover.brick.clear', { place: label })}
            title={t('cover.brick.clear', { place: label })}
            onClick={() => onChange(null)}
          >
            <X />
          </Button>
        )}
      </div>
    </div>
  )
}
