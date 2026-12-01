import { useTranslation } from 'react-i18next'
import type { CoverPaletteColour, CoverSwatch, CoverTitleColour } from '@/lib/api/types'
import { NO_COLOUR, colourFill, styleName } from '@/lib/styleBrick'
import { ColourField } from '@/components/ColourField'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import {
  Swatch,
  Swatches,
  isOn,
  swatchOf,
  useDictionaryColours,
} from '@/features/work/tabs/cover/Swatches'

type Kind = CoverTitleColour['kind']

const KINDS: readonly Kind[] = ['contrast', 'harmonious', 'colour']

interface Props {
  colour: CoverTitleColour
  /** The channel's palette, from its card. */
  palette: CoverPaletteColour[]
  /** The ground's colour, when one is chosen: what contrast is read against. */
  ground: string | null
  disabled?: boolean
  onChange: (colour: CoverTitleColour) => void
}

/** What a colour of its own starts at when there is no swatch to start from. */
const UNPICKED: CoverSwatch = { name: '', color: NO_COLOUR, stops: [] }

/**
 * What colour the title is lettered in (v0.173): whatever reads on the
 * ground, colours taken from the picture, or a colour of its own - a swatch
 * of the channel's palette or of the dictionary's accents, or one typed.
 *
 * Said once in the prompt: by the lettering, where its words have a place
 * for the colour, else in the title's own sentence - the backend decides.
 */
export function TitleColourPick({ colour, palette, ground, disabled, onChange }: Props) {
  const { t } = useTranslation()
  const dictionary = useDictionaryColours('accent')
  const own = colour.kind === 'colour' ? colour : null
  const pick = (swatch: CoverSwatch) => onChange({ kind: 'colour', ...swatch })

  return (
    <div className="flex flex-col gap-1.5">
      <SegmentedControl
        aria-label={t('cover.titleColour.title')}
        value={colour.kind}
        disabled={disabled}
        onValueChange={(next) => {
          const kind = next as Kind
          if (kind === colour.kind) return
          if (kind === 'colour') {
            // Start from the house colour, else from the first accent.
            const first = palette[0]
            const brick = dictionary[0]
            pick(
              first !== undefined
                ? { name: first.name, color: first.color, stops: [] }
                : brick !== undefined
                  ? swatchOf(brick)
                  : UNPICKED,
            )
          } else onChange({ kind })
        }}
        className="w-fit"
      >
        {KINDS.map((kind) => (
          <Segment key={kind} value={kind} className="px-2 text-xs">
            {t(`cover.titleColour.${kind}`)}
          </Segment>
        ))}
      </SegmentedControl>
      {colour.kind === 'contrast' && (
        <span className="text-xs text-faint">
          {ground === null
            ? t('cover.titleColour.contrastNoGround')
            : t('cover.titleColour.contrastHint')}
        </span>
      )}
      {colour.kind === 'harmonious' && (
        <span className="text-xs text-faint">{t('cover.titleColour.harmoniousHint')}</span>
      )}
      {own !== null && (
        <>
          {palette.length > 0 && (
            <Swatches label={t('cover.titleColour.fromChannel')}>
              {palette.map((one) => (
                <Swatch
                  key={one.id}
                  name={`${one.name} · ${one.color}`}
                  fill={one.color}
                  on={isOn(own, [one.color])}
                  disabled={disabled}
                  onClick={() => pick({ name: one.name, color: one.color, stops: [] })}
                />
              ))}
            </Swatches>
          )}
          {dictionary.length > 0 && (
            <Swatches label={t('cover.titleColour.fromDictionary')}>
              {dictionary.map((brick) => (
                <Swatch
                  key={brick.id}
                  name={`${styleName(brick)} · ${brick.colours.join(' → ')}`}
                  fill={colourFill(brick.colours)}
                  on={isOn(own, brick.colours)}
                  disabled={disabled}
                  onClick={() => pick(swatchOf(brick))}
                />
              ))}
            </Swatches>
          )}
          <ColourField
            label={t('cover.titleColour.hex')}
            value={own.color}
            onChange={(color) => {
              // Typed by hand, it is one colour with no name.
              if (color.toUpperCase() !== own.color.toUpperCase())
                pick({ name: '', color, stops: [] })
            }}
          />
        </>
      )}
    </div>
  )
}
