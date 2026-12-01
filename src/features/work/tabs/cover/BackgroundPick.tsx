import { useTranslation } from 'react-i18next'
import type { CoverBackground, CoverPaletteColour, StyleBrick } from '@/lib/api/types'
import { colourFill, styleName } from '@/lib/styleBrick'
import { say, styleTypesOf, useProfile } from '@/lib/useProfile'
import { ColourField } from '@/components/ColourField'
import { Swatch, Swatches, isOn, useDictionaryColours } from '@/features/work/tabs/cover/Swatches'

interface Props {
  background: CoverBackground | null
  /** The channel's palette, from its card: grounds of the cover's own. */
  palette: CoverPaletteColour[]
  disabled?: boolean
  onChange: (background: CoverBackground | null) => void
}

/** One group of grounds under its caption. */
interface Group {
  key: string
  label: string
  bricks: StyleBrick[]
}

/**
 * The ground of the picture: the channel's palette, then the dictionary's
 * grounds in groups by their family (v0.173), each drawn as its colour - and
 * a colour typed as `#RRGGBB`, which no brick holds.
 *
 * A row of swatches rather than a list, the mockup's way: a ground is picked
 * by the eye against the rest of the cover, and its name is the tooltip.
 * A colour of the palette or one typed is kept on the cover itself; a brick
 * is kept by its id, and a change to it reaches every cover on it. Only
 * grounds: an accent is a colour form too, and is picked as the accent.
 */
export function BackgroundPick({ background, palette, disabled, onChange }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const grounds = useDictionaryColours('colour')
  const brickId = typeof background === 'string' ? background : null
  const own = background !== null && typeof background !== 'string' ? background : null
  const chosen = grounds.find((brick) => brick.id === brickId)

  // By family, in the order the type lists its families; the owner's own -
  // filed under none - last.
  const groups: Group[] = []
  for (const brick of grounds) {
    const type = styleTypesOf(config).find((one) => one.key === brick.type_key)
    const family = type?.families?.find((one) => one.key === brick.family)
    const key = family === undefined ? `${brick.type_key}:` : `${brick.type_key}:${family.key}`
    let group = groups.find((one) => one.key === key)
    if (group === undefined) {
      group = {
        key,
        label: family === undefined ? t('cover.ground.own') : say(family.label),
        bricks: [],
      }
      groups.push(group)
    }
    group.bricks.push(brick)
  }
  groups.sort((a, b) => Number(a.key.endsWith(':')) - Number(b.key.endsWith(':')))

  const said =
    own !== null
      ? [own.name, own.color].filter((part) => part.trim() !== '').join(' · ')
      : chosen !== undefined
        ? `${styleName(chosen)} · ${chosen.colours.join(' → ')}`
        : brickId !== null
          ? t('cover.brick.gone')
          : t('cover.ground.none')

  return (
    <div className="flex flex-col gap-1.5">
      {palette.length > 0 && (
        <Swatches label={t('cover.ground.fromChannel')}>
          {palette.map((colour) => {
            const on = isOn(own, [colour.color])
            return (
              <Swatch
                key={colour.id}
                square
                name={`${colour.name} · ${colour.color}`}
                fill={colour.color}
                on={on}
                disabled={disabled}
                onClick={() =>
                  onChange(on ? null : { name: colour.name, color: colour.color, stops: [] })
                }
              />
            )
          })}
        </Swatches>
      )}
      {groups.map((group) => (
        <Swatches key={group.key} label={group.label}>
          {group.bricks.map((brick) => {
            const on = brick.id === brickId
            return (
              <Swatch
                key={brick.id}
                square
                name={`${styleName(brick)} · ${brick.colours.join(' → ')}`}
                fill={colourFill(brick.colours)}
                on={on}
                disabled={disabled}
                onClick={() => onChange(on ? null : brick.id)}
              />
            )
          })}
        </Swatches>
      ))}
      <div className="flex flex-wrap items-center gap-2">
        <ColourField
          label={t('cover.ground.hex')}
          value={own?.color ?? chosen?.colours[0] ?? ''}
          onChange={(color) => {
            if (color.toUpperCase() !== own?.color.toUpperCase())
              onChange({ name: '', color, stops: [] })
          }}
        />
        <span className="min-w-0 truncate font-mono text-xs text-faint">{said}</span>
      </div>
    </div>
  )
}
