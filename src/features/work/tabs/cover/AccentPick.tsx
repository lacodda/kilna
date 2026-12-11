import { useTranslation } from 'react-i18next'
import type { CoverPaletteColour, CoverSwatch } from '@/lib/api/types'
import { HEX, colourFill, styleName } from '@/lib/styleBrick'
import { DraftText } from '@/features/cover/Section'
import {
  Swatch,
  Swatches,
  isOn,
  swatchOf,
  useDictionaryColours,
} from '@/features/work/tabs/cover/Swatches'

interface Props {
  accent: CoverSwatch | null
  /** The channel's palette, from its card. */
  palette: CoverPaletteColour[]
  disabled?: boolean
  onChange: (accent: CoverSwatch | null) => void
}

/**
 * The colour the composition and the lettering lean on: the disc behind the
 * hero, a drip of the lettering, a highlighted word of the captions.
 *
 * Offered from the channel's palette first - the house colours - and then
 * from the accents of the style dictionary (v0.90.3), one colour or a
 * gradient. Picked, it belongs to the cover, copied with the words a
 * generator is given for it - a palette's line is a note about the colour,
 * and "hot pink" draws better than a hex alone. Both can be written here; a
 * colour typed by hand is one colour.
 */
export function AccentPick({ accent, palette, disabled, onChange }: Props) {
  const { t } = useTranslation()
  const dictionary = useDictionaryColours('accent')
  const stops = accent?.stops ?? []

  return (
    <div className="flex flex-col gap-1.5">
      {palette.length === 0 && dictionary.length === 0 && (
        <p className="text-xs text-faint">{t('cover.accent.noPalette')}</p>
      )}
      {palette.length > 0 && (
        <Swatches label={t('cover.accent.fromChannel')}>
          {palette.map((colour) => {
            const on = isOn(accent, [colour.color])
            return (
              <Swatch
                key={colour.id}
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
      {dictionary.length > 0 && (
        <Swatches label={t('cover.accent.fromDictionary')}>
          {dictionary.map((brick) => {
            const on = isOn(accent, brick.colours)
            return (
              <Swatch
                key={brick.id}
                name={`${styleName(brick)} · ${brick.colours.join(' → ')}`}
                fill={colourFill(brick.colours)}
                on={on}
                disabled={disabled}
                onClick={() => onChange(on ? null : swatchOf(brick))}
              />
            )
          })}
        </Swatches>
      )}
      {stops.length > 1 && (
        <p className="flex items-center gap-2 font-mono text-xs text-faint">
          <span
            aria-hidden
            className="inline-block h-3 w-10 rounded-sm ring-1 ring-line-2 forced-datum"
            style={{ background: colourFill(stops) }}
          />
          {t('cover.accent.gradient', { stops: stops.join(' → ') })}
        </p>
      )}
      <div className="grid grid-cols-[minmax(0,1fr)_7rem] gap-1.5">
        <DraftText
          single
          label={t('cover.accent.words')}
          value={accent?.name ?? ''}
          placeholder={t('cover.accent.wordsPlaceholder')}
          disabled={disabled || accent === null}
          onCommit={(name) => accent !== null && onChange({ ...accent, name })}
        />
        <DraftText
          single
          label={t('cover.accent.colour')}
          value={accent?.color ?? ''}
          placeholder="#RRGGBB"
          disabled={disabled}
          onCommit={(text) => {
            const color = text.trim().toUpperCase()
            if (color === '') onChange(null)
            // The same first colour typed back keeps the gradient; another
            // colour typed by hand is one colour.
            else if (HEX.test(color) && color !== accent?.color.toUpperCase())
              onChange({ name: accent?.name ?? '', color, stops: [] })
          }}
        />
      </div>
    </div>
  )
}
