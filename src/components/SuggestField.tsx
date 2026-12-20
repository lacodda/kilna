import { useState } from 'react'
import { typedWords } from '@/lib/typedWords'
import {
  Combobox,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
  ComboboxPopup,
} from '@/components/ui/combobox'

/** How many of the words in use are offered at once. */
const OFFERED = 8

/**
 * A word of one's own, with the ones already in use offered as it is typed -
 * a topic, so the second thing about the kitchen is filed under the same
 * words as the first.
 *
 * What is typed is the value: the list only offers, and a word nobody has
 * used yet is as good as any.
 */
export function SuggestField({
  label,
  value,
  known,
  onChange,
  onCommit,
  placeholder,
  id,
}: {
  label: string
  value: string
  /** The words in use. */
  known: readonly string[]
  onChange: (value: string) => void
  /** The field was left: the moment a form that saves by field saves it. */
  onCommit?: () => void
  placeholder?: string
  id?: string
}) {
  const [open, setOpen] = useState(false)
  const typed = value.trim().toLowerCase()
  const suggestions = known
    .filter((name) => name.toLowerCase() !== typed && name.toLowerCase().includes(typed))
    .slice(0, OFFERED)

  return (
    <Combobox
      items={suggestions}
      filter={null}
      // What is typed is the value, bound as the text it is (v0.166); a word
      // picked from the list becomes what is typed.
      inputValue={value}
      onInputValueChange={typedWords(onChange)}
      onValueChange={(next) => {
        if (typeof next === 'string') onChange(next)
      }}
      open={open && suggestions.length > 0}
      onOpenChange={setOpen}
    >
      <ComboboxInput id={id} aria-label={label} placeholder={placeholder} onBlur={onCommit} />
      <ComboboxPopup className="p-1">
        <ComboboxList>
          {(name: string) => (
            <ComboboxItem key={name} value={name} className="rounded-md px-2 py-1 text-sm">
              {name}
            </ComboboxItem>
          )}
        </ComboboxList>
      </ComboboxPopup>
    </Combobox>
  )
}
