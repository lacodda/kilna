import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import type { Applied, Proposal } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { openExternal } from '@/lib/link'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { labelOf, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { ProposalCard } from '@/features/assistant/ProposalCard'

interface Props {
  messageId: string
  proposal: Extract<Proposal, { kind: 'discard' }>
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
}

/**
 * A work an agent says belongs in the trash (v0.250, ADR 0145): which one,
 * why, and what there is to weigh first - that kilna has it out, its link,
 * and what was made from it, which stays.
 *
 * The work is a press away, because "entered twice" is checked by looking at
 * it. What goes is a deletion like any other: the toast takes it back, and
 * so does the trash.
 */
export function ProposedDiscard({ messageId, proposal, applied, dismissed }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const profile = useProfile()
  const answered = applied !== null || dismissed
  const { out_on: outOn, url } = proposal
  const made = proposal.source_of ?? []

  const discard = useApplyProposal({
    messageId,
    message: t('assistant.discard.done', { title: proposal.work_title }),
    gesture: true,
    refresh: [
      ...refresh.works,
      ...refresh.release,
      keys.links,
      keys.deletions,
      keys.pendingProposals,
      keys.allChats,
    ],
  })

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.discard.title')}
      applied={applied}
      dismissed={dismissed}
      applyLabel={t('assistant.discard.apply')}
      onApply={() => discard.mutate(undefined)}
      applying={discard.isPending}
      appliedLabel={t('assistant.discard.mark')}
      afterApplied={
        <Button size="sm" variant="link" onClick={() => void navigate('/trash')}>
          {t('assistant.discard.openTrash')}
        </Button>
      }
      warnings={
        outOn === undefined ? [] : [t('assistant.discard.isOut', { day: formatDay(outOn) })]
      }
    >
      <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
        <b className="text-sm font-semibold text-text selectable">{proposal.work_title}</b>
        <span>{labelOf(profile.config.work_kinds, proposal.work_kind)}</span>
        {!answered && (
          <Button
            size="xs"
            variant="link"
            onClick={() => void navigate(`/works/${proposal.work_id}`)}
          >
            {t('assistant.openWork')}
          </Button>
        )}
        {url !== undefined && (
          <Button size="xs" variant="link" onClick={() => void openExternal(url)}>
            {t('assistant.discard.openLink')}
          </Button>
        )}
      </div>
      <p className="selectable whitespace-pre-wrap text-text">{proposal.reason}</p>
      {made.length > 0 && <p>{t('assistant.discard.sourceOf', { titles: made.join(', ') })}</p>}
    </ProposalCard>
  )
}
