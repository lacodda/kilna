import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { BankOffer } from '@/lib/api/types'
import { offersFor } from '@/lib/bank'
import { queries } from '@/lib/query/queries'
import { OfferedField, OfferedRow } from '@/components/OfferedField'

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
 */
export function BankField({ workId, field, ...box }: Props) {
  const { t } = useTranslation()
  // Asked for once the box is entered: a month's table holds thirteen of them.
  const [entered, setEntered] = useState(false)
  const offers = useQuery({ ...queries.bankOffers(workId, field), enabled: entered })
  const byName = new Map((offers.data ?? []).map((offer) => [offer.name, offer]))

  return (
    <OfferedField
      {...box}
      offers={t('bank.offers', { field: box.label })}
      offered={(typed) => offersFor(offers.data ?? [], typed).map((offer) => offer.name)}
      onOpened={() => setEntered(true)}
    >
      {(name) => {
        const offer = byName.get(name)
        if (offer === undefined) return null
        const why = whyNot(offer)
        return (
          <OfferedRow
            key={offer.fact_id}
            words={name}
            said={[why, offer.group, ...offer.attributes]
              .filter((part) => part !== null)
              .join(' · ')}
            dim={why !== null}
          />
        )
      }}
    </OfferedField>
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
