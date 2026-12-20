import { useTranslation } from 'react-i18next'
import type { Publication } from '@/lib/api/types'
import { closingOf } from '@/lib/availability'
import { formatDay } from '@/lib/format'
import { badgeVariantOf } from '@/lib/markIcon'
import { today } from '@/lib/month'
import { FACT_TONE, publicationFact } from '@/lib/overview'
import { say as sayLabel, useProfile, vocabularyOf } from '@/lib/useProfile'
import { ClosedMark } from '@/components/ClosedMark'
import { Chip } from '@/components/ui/chip'

/**
 * Where a publication stands, in one chip: out, booked or late with its day,
 * and the word of its status while nothing of it is planned.
 */
export function PublicationFactChip({ publication }: { publication: Publication }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const fact = publicationFact(publication, today())
  const closing = publication.release === null ? null : closingOf(publication.release)

  if (fact.said === 'status') {
    const status = vocabularyOf(profile.config, publication.kind).statuses.find(
      (known) => known.key === publication.status,
    )
    return (
      <Chip variant={badgeVariantOf(status?.colour)}>
        {status === undefined ? publication.status : sayLabel(status.label)}
      </Chip>
    )
  }
  return (
    <Chip variant={FACT_TONE[fact.said]}>
      {closing !== null && <ClosedMark closing={closing} />}
      {t(`publications.${fact.said}`, {
        day: fact.time === null ? formatDay(fact.day) : `${formatDay(fact.day)} · ${fact.time}`,
      })}
    </Chip>
  )
}
