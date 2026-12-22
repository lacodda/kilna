import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Sparkles } from 'lucide-react'
import { settleSection } from '@/lib/api/canon'
import type { CardView } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Button } from '@/components/ui/button'
import { proposedFor } from '@/features/characters/useWaiting'

/**
 * What the assistant proposed for an open card and nobody has settled, said
 * in words over the card (v0.141, FR-18 18.2): how many, a press to go to the
 * first, and one to accept them all - each section's drafts settled as that
 * section's own button settles them. Nothing when there is nothing waiting.
 */
export function ProposalsBanner({ view }: { view: CardView }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const navigate = useNavigate()
  const drafts = view.facts.filter(({ fact }) => fact.status === 'draft')
  const sections = [...new Set(drafts.map(({ fact }) => fact.section))]
  const accept = useAppMutation({
    mutationFn: async () => {
      let settled = 0
      for (const section of sections) settled += await settleSection(view.card.id, section)
      return settled
    },
    failure: 'canon.settleFailed',
    onSuccess: (count: number) =>
      announceEdited({
        client,
        message: t('canon.sectionSettled', { count }),
        refresh: refresh.canon,
      }),
  })
  // Facts still in proposals are answered in the queue (v1.21); the drafts
  // under them stand on the card and are settled here.
  const proposals = (useQuery(queries.canonProposals()).data ?? []).filter((one) =>
    one.cards.includes(view.card.id),
  )
  const proposed = proposedFor(proposals, view.card.id)
  const queued = proposals.length > 0 && (
    <div
      role="status"
      className="flex flex-wrap items-center gap-2 rounded-md bg-info-soft px-2.5 py-1.5 text-sm text-info"
    >
      <Sparkles aria-hidden className="size-4 shrink-0" />
      <span className="flex-1">
        {proposed > 0
          ? t('canon.factsProposed', { count: proposed })
          : t('canon.changesProposed', { count: proposals.length })}
      </span>
      <Button
        size="xs"
        variant="primary"
        onClick={() => void navigate(`/proposals/${proposals[0]!.message_id}`)}
      >
        {t('canon.toQueue')}
      </Button>
    </div>
  )
  if (drafts.length === 0) return queued || null
  return (
    <>
      {queued}
      <div
        role="status"
        className="flex flex-wrap items-center gap-2 rounded-md bg-info-soft px-2.5 py-1.5 text-sm text-info"
      >
        <Sparkles aria-hidden className="size-4 shrink-0" />
        <span className="flex-1">{t('canon.proposalsWaiting', { count: drafts.length })}</span>
        <Button
          size="xs"
          variant="ghost"
          onClick={() =>
            document
              .querySelector('[data-draft]')
              ?.scrollIntoView({ block: 'center', behavior: 'smooth' })
          }
        >
          {t('canon.reviewProposals')}
        </Button>
        <Button
          size="xs"
          variant="primary"
          disabled={accept.isPending}
          onClick={() => accept.mutate()}
        >
          {t('canon.acceptProposals')}
        </Button>
      </div>
    </>
  )
}
