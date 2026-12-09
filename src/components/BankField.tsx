import { useId, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { BankOffer } from '@/lib/api/types'
import { offersFor } from '@/lib/bank'
import { queries } from '@/lib/query/queries'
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
  workId: string
  /** The key of the work's field, the one a bank is bound to. */
  field: string
  label: string
  labelHidden?: boolean
  value: string | null
  /** The field's new words, `null` for none. */
  onCommit: (value: string | null) => void
  className?: string
}

/**
 * A work's field whose words name an item of the bank - a track's tradition
 * (v0.179, FR-20 20.2): the items are offered where the field is written, the
 * free ones first, and one that is not free says why - resting until a month,
 * locked, or named by another work that has not gone out yet.
 *
 * Picking writes the field and nothing else. Until v0.179 the field was typed
 * from memory with the bank open on another screen, and the item is still
 * marked used by the release going out, as it was: a work that names an item
 * and never ships has used nothing. Any other words are taken too - the bank
 * advises, and the field is the person's.
 *
 * Drawn and left the way an InlineField is: Enter or leaving keeps a change,
 * Escape puts back what was there.
 */
export function BankField({
  workId,
  field,
  label,
  labelHidden = false,
  value,
  onCommit,
  className,
}: Props) {
  const { t } = useTranslation()
  const id = useId()
  const input = useRef<HTMLInputElement>(null)
  const stored = value ?? ''
  const [open, setOpen] = useState(false)
  // Asked for once the box is entered: a month's table holds thirteen of them.
  const offers = useQuery({ ...queries.bankOffers(workId, field), enabled: open })

  // What is typed, and the words it was typed over: once the stored ones
  // move - the write landed, an undo - they win.
  const [typed, setTyped] = useState<{ over: string; text: string } | null>(null)
  if (typed !== null && typed.over !== stored) setTyped(null)
  const text = typed !== null && typed.over === stored ? typed.text : stored

  // The whole bank until something is typed over the words that stand.
  const offered = offersFor(offers.data ?? [], text === stored ? '' : text)
  const byName = new Map(offered.map((offer) => [offer.name, offer]))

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
        items={offered.map((offer) => offer.name)}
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
          <ComboboxList aria-label={t('bank.offers', { field: label })}>
            {(name: string) => {
              const offer = byName.get(name)
              if (offer === undefined) return null
              const why = whyNot(offer)
              return (
                <ComboboxItem
                  key={offer.fact_id}
                  value={name}
                  className={cn('rounded-md px-2 py-1', why !== null && 'text-dim')}
                >
                  <span className="flex min-w-0 flex-col">
                    <span className="truncate text-sm">{name}</span>
                    {(why !== null || offer.group !== null || offer.attributes.length > 0) && (
                      <span className="truncate text-2xs text-faint">
                        {[why, offer.group, ...offer.attributes]
                          .filter((part) => part !== null)
                          .join(' · ')}
                      </span>
                    )}
                  </span>
                </ComboboxItem>
              )
            }}
          </ComboboxList>
        </ComboboxPopup>
      </Combobox>
    </div>
  )

  /** Why an item is not free for this work; `null` when it is. */
  function whyNot(offer: BankOffer): string | null {
    if (offer.state === 'locked') return t('bank.locked')
    if (offer.state === 'cooldown') {
      return t('bank.restingUntil', { month: offer.until ?? '' })
    }
    if (offer.claimed_by !== null) return t('bank.claimedBy', { title: offer.claimed_by.title })
    return null
  }
}
