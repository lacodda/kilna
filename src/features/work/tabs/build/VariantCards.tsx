import { useTranslation } from 'react-i18next'
import { Check } from 'lucide-react'
import type { ShortStyle, ShortView } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { nameOfVariant, worn } from '@/lib/shorts/style'
import { TileButton } from '@/components/ui/tile-button'
import { ShortThumb } from '@/features/shorts/ShortFrame'

/**
 * The variants a short may wear, each a card with the frame drawn in it
 * (v0.267): the calendar's first, saying which one the day falls on, then
 * the style's own in their order. The words under a name are read off the
 * look, so a card says what sets it apart before the picture is made out.
 */
export function VariantCards({
  view,
  given,
  onPick,
}: {
  view: ShortView
  /** The variant given by hand; none while the calendar decides. */
  given: string | null
  onPick: (key: string | null) => void
}) {
  const { t } = useTranslation()
  const round = view.style.variants.find((variant) => variant.key === view.round?.key)

  const looksOf = (look: ShortStyle) =>
    [
      t(`shorts.patterns.${look.ground.pattern}`),
      ...(look.wave.on ? [t(`shorts.waves.${look.wave.kind}`)] : []),
    ].join(' · ')

  const cards = [
    {
      key: null,
      name: t('shorts.byCalendar'),
      look: worn(view.style, round),
      note:
        round === undefined
          ? ''
          : view.goes_out === null
            ? t('shorts.roundUndated', { name: nameOfVariant(round) })
            : t('shorts.roundGives', {
                day: formatDay(view.goes_out),
                name: nameOfVariant(round),
              }),
    },
    ...view.style.variants.map((variant) => {
      const look = worn(view.style, variant)
      return { key: variant.key, name: nameOfVariant(variant), look, note: looksOf(look) }
    }),
  ]

  return (
    <ul aria-label={t('shorts.variant')} className="flex flex-col gap-1.5">
      {cards.map((card) => {
        const chosen = card.key === given
        return (
          <li key={card.key ?? ''} className="flex flex-col">
            <TileButton
              aria-pressed={chosen}
              selected={chosen}
              className="flex-row items-center gap-2.5 p-1.5"
              onClick={() => {
                if (!chosen) onPick(card.key)
              }}
            >
              <ShortThumb look={card.look} title={view.title} cover={view.cover} />
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <b className="truncate text-sm font-semibold">{card.name}</b>
                <span className="text-xs text-dim">{card.note}</span>
              </span>
              {chosen && <Check aria-hidden className="mr-1 size-4 shrink-0 text-accent" />}
            </TileButton>
          </li>
        )
      })}
    </ul>
  )
}
