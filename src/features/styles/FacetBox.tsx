import { useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { X } from 'lucide-react'
import { AXES, facetKey } from '@/lib/facets'
import {
  Combobox,
  ComboboxChip,
  ComboboxChipRemove,
  ComboboxChips,
  ComboboxCollection,
  ComboboxEmpty,
  ComboboxGroup,
  ComboboxGroupLabel,
  ComboboxInput,
  ComboboxItem,
  ComboboxItemIndicator,
  ComboboxList,
  ComboboxPopup,
  ComboboxValue,
} from '@/components/ui/combobox'

/** One thing a style is found by, with the word the window has for it. */
interface Choice {
  value: string
  label: string
}

interface Group {
  label: string
  items: Choice[]
}

interface Props {
  label: string
  placeholder: string
  value: readonly string[]
  onChange: (next: string[]) => void
  /** Packs offered after the axes, where a pack is one of the things asked. */
  packs?: readonly Choice[]
  className?: string
}

/**
 * What a style is found by, picked from the vocabulary (v1.0): the held
 * facets as chips, the rest by axis under the box. One box for the open
 * style, which holds them, and for the dictionary, which narrows by them.
 */
export function FacetBox({ label, placeholder, value, onChange, packs = [], className }: Props) {
  const { t } = useTranslation()
  const box = useRef<HTMLDivElement>(null)
  const groups: Group[] = AXES.map(({ axis, values }) => ({
    label: t(`styles.facets.axis.${axis}`),
    items: values.map((one) => {
      const facet = `${axis}:${one}`
      return { value: facet, label: t(`styles.facets.values.${facetKey(facet)}`) }
    }),
  }))
  if (packs.length > 0) groups.push({ label: t('styles.facets.pack'), items: [...packs] })
  const every = groups.flatMap((group) => group.items)
  // A pack whose last style is gone is still asked for until it is let go.
  const held = value.map(
    (one) => every.find((choice) => choice.value === one) ?? { value: one, label: one },
  )

  return (
    <Combobox
      multiple
      items={groups}
      value={held}
      isItemEqualToValue={(a: Choice, b: Choice) => a.value === b.value}
      onValueChange={(next: Choice[]) => onChange(next.map((one) => one.value))}
    >
      <ComboboxChips ref={box} className={className}>
        <ComboboxValue>
          {(chosen: Choice[]) => (
            <>
              {chosen.map((one) => (
                <ComboboxChip key={one.value} aria-label={one.label}>
                  {one.label}
                  <ComboboxChipRemove aria-label={t('styles.facets.remove', { facet: one.label })}>
                    <X aria-hidden className="size-3" />
                  </ComboboxChipRemove>
                </ComboboxChip>
              ))}
              <ComboboxInput
                bare
                aria-label={label}
                placeholder={chosen.length === 0 ? placeholder : undefined}
              />
            </>
          )}
        </ComboboxValue>
      </ComboboxChips>
      <ComboboxPopup anchor={box} align="start" className="max-h-80 min-w-64 overflow-y-auto p-1">
        <ComboboxEmpty>{t('styles.facets.none')}</ComboboxEmpty>
        <ComboboxList>
          {(group: Group) => (
            <ComboboxGroup key={group.label} items={group.items}>
              <ComboboxGroupLabel>{group.label}</ComboboxGroupLabel>
              <ComboboxCollection>
                {(one: Choice) => (
                  <ComboboxItem key={one.value} value={one}>
                    {one.label}
                    <ComboboxItemIndicator className="ml-auto text-accent">✓</ComboboxItemIndicator>
                  </ComboboxItem>
                )}
              </ComboboxCollection>
            </ComboboxGroup>
          )}
        </ComboboxList>
      </ComboboxPopup>
    </Combobox>
  )
}
