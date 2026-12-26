import { useId, useRef, useState, type ReactNode } from 'react'
import { typedWords } from '@/lib/typedWords'
import { cn } from '@/lib/utils'
import {
  Combobox,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
  ComboboxPopup,
} from '@/components/ui/combobox'

interface Props {
  label: string
  labelHidden?: boolean
  value: string | null
  /** The field's new words, `null` for none. */
  onCommit: (value: string | null) => void
  className?: string
  /** What the list is called. */
  offers: string
  /** The words offered for what is typed: `''` is all of them. */
  offered: (typed: string) => readonly string[]
  /** One of them as the list draws it. */
  children: (words: string) => ReactNode
  /** Said under the list: where its words come from. */
  foot?: ReactNode
  /** The list was opened: the moment to ask for what it offers. */
  onOpened?: () => void
}

/**
 * A work's field whose words are offered from somewhere - a bank, the style
 * dictionary - and are still the person's: any others are taken too.
 *
 * Drawn and left the way an InlineField is: Enter or leaving keeps a change,
 * Escape puts back what was there.
 */
export function OfferedField({
  label,
  labelHidden = false,
  value,
  onCommit,
  className,
  offers,
  offered: offeredFor,
  children,
  foot,
  onOpened,
}: Props) {
  const id = useId()
  const input = useRef<HTMLInputElement>(null)
  const stored = value ?? ''
  const [open, setOpen] = useState(false)

  // What is typed, and the words it was typed over: once the stored ones
  // move - the write landed, an undo - they win.
  const [typed, setTyped] = useState<{ over: string; text: string } | null>(null)
  if (typed !== null && typed.over !== stored) setTyped(null)
  const text = typed !== null && typed.over === stored ? typed.text : stored

  // Everything until something is typed over the words that stand.
  const offered = offeredFor(text === stored ? '' : text)

  const commit = (words: string) => {
    const next = words.trim()
    setTyped({ over: stored, text: next })
    if (next !== stored) onCommit(next === '' ? null : next)
  }
  // A pick has kept its words by the time the box is left.
  const picked = useRef(false)

  return (
    <div className={cn('flex min-w-0 flex-col gap-0.5', className)}>
      <label htmlFor={id} className={cn('caption', labelHidden && 'sr-only')}>
        {label}
      </label>
      <Combobox
        items={[...offered]}
        filter={null}
        value={null}
        inputValue={text}
        onInputValueChange={typedWords((next) => setTyped({ over: stored, text: next }))}
        onValueChange={(next) => {
          if (typeof next !== 'string') return
          picked.current = true
          commit(next)
          setOpen(false)
          input.current?.blur()
        }}
        open={open && offered.length > 0}
        onOpenChange={setOpen}
      >
        <ComboboxInput
          ref={input}
          id={id}
          bare
          placeholder="—"
          autoComplete="off"
          onFocus={() => {
            picked.current = false
            setOpen(true)
            onOpened?.()
          }}
          onBlur={() => {
            setOpen(false)
            if (!picked.current && text.trim() !== stored) commit(text)
          }}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              // Taken here, so the panel around the field stays open.
              event.stopPropagation()
              setTyped(null)
              setOpen(false)
              return
            }
            if (event.key !== 'Enter' || event.nativeEvent.isComposing) return
            // With an item under the arrows Enter takes it, and the list's
            // own handler does that.
            if (event.currentTarget.getAttribute('aria-activedescendant') !== null) return
            event.currentTarget.blur()
          }}
          className={cn(
            '-ml-1.5 h-control-sm w-full min-w-0 flex-none rounded-sm border border-transparent px-1.5',
            'text-ellipsis transition-colors hover:border-line-2 hover:bg-soft',
            'focus:border-accent focus:bg-soft',
          )}
        />
        <ComboboxPopup align="start" className="max-h-80 min-w-64 overflow-y-auto p-1">
          <ComboboxList aria-label={offers}>{children}</ComboboxList>
          {foot !== undefined && (
            <p className="mx-1 mt-1 border-t border-line px-1 pt-1.5 pb-0.5 text-2xs text-faint">
              {foot}
            </p>
          )}
        </ComboboxPopup>
      </Combobox>
    </div>
  )
}

/** A row of the list: the words, and a line of what they come to. */
export function OfferedRow({
  words,
  said,
  dim = false,
}: {
  words: string
  /** The line under them; nothing where there is nothing to say. */
  said?: string
  dim?: boolean
}) {
  return (
    <ComboboxItem value={words} className={cn('rounded-md px-2 py-1', dim && 'text-dim')}>
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-sm">{words}</span>
        {said !== undefined && said !== '' && (
          <span className="truncate text-2xs text-faint">{said}</span>
        )}
      </span>
    </ComboboxItem>
  )
}
