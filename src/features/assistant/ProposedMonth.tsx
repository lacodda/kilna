import { useTranslation } from 'react-i18next'
import type { Applied, MonthProposal } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { ProposalCard } from '@/features/assistant/ProposalCard'
import { ProposalChecklist } from '@/features/assistant/ProposalChecklist'

interface Props {
  messageId: string
  proposal: MonthProposal
  applied: Applied | null
  dismissed: boolean
}

/**
 * A month's drafts an agent wrote in one pass (v0.153, FR-20 20.4), with the
 * checklist the space's quotas give over the month as it would stand - before
 * anything is written - and the one button that applies all of it: every
 * work renamed and filled, its texts kept, the bank's items it takes marked
 * used. One undo takes it back. The message above reads each work.
 */
export function ProposedMonth({ messageId, proposal, applied, dismissed }: Props) {
  const { t } = useTranslation()
  const count = proposal.items.length
  const apply = useApplyProposal({
    messageId,
    message: t('month.applied', { count }),
    refresh: [
      keys.works,
      keys.catalogue,
      keys.collections,
      keys.canon,
      keys.calendar,
      keys.register,
    ],
  })

  return (
    <ProposalCard
      messageId={messageId}
      title={t('month.proposed', { count })}
      applied={applied}
      dismissed={dismissed}
      applyLabel={t('month.applyAll', { count })}
      onApply={() => {
        apply.mutate(undefined)
      }}
      applying={apply.isPending}
      appliedLabel={t('month.appliedMark')}
    >
      {applied === null && !dismissed && <ProposalChecklist messageId={messageId} />}
    </ProposalCard>
  )
}
