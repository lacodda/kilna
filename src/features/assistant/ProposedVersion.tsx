import { useTranslation } from 'react-i18next'
import type { Applied, VersionProposal } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { say, useVocabulary } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { ProposalCard } from '@/features/assistant/ProposalCard'
import { useFollowed } from '@/features/assistant/useFollowed'
import { VersionDiff } from '@/features/assistant/VersionDiff'

interface Props {
  workId: string
  messageId: string
  proposal: VersionProposal
  /** The text it would keep: the answer above the card. */
  body: string
  /** The version the chat was started on, when it was. */
  from: string | null
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
  /** Opens the dialog for a person who wants another role, a name, or to
   * make it current on the way in. */
  onChoose: () => void
}

/**
 * A version an agent proposed, next to the button that keeps it.
 *
 * One click keeps it under the role the agent named, not current — an answer
 * worth keeping is not yet an answer worth standing behind, the dialog's own
 * default. The dialog is one click further for the person who wants to
 * change any of that first.
 *
 * While it waits, the card says how much the text changes in the version it
 * would follow, and shows the lines on a press (v1.38).
 */
export function ProposedVersion({
  workId,
  messageId,
  proposal,
  body,
  from,
  applied,
  dismissed,
  onChoose,
}: Props) {
  const { t } = useTranslation()
  const roles = useVocabulary(workId).version_roles
  const roleLabel = roles.find((r) => r.key === proposal.role)?.label
  const role = roleLabel === undefined ? proposal.role : say(roleLabel)

  // Once it is answered there is nothing to weigh, and the text may be the
  // very version it would be compared with.
  const waits = applied === null && !dismissed
  const followed = useFollowed(workId, proposal.role, [proposal.from, from], waits)

  const apply = useApplyProposal({
    messageId,
    message: t('assistant.inserted'),
    refresh: [keys.versions(workId), keys.work(workId), keys.works],
  })

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.proposedVersion')}
      applied={applied}
      dismissed={dismissed}
      applyLabel={t('assistant.insert')}
      onApply={() => {
        apply.mutate(undefined)
      }}
      applying={apply.isPending}
      more={
        <Button size="sm" variant="ghost" disabled={apply.isPending} onClick={onChoose}>
          {t('assistant.insertChoose')}
        </Button>
      }
      appliedLabel={t('assistant.versionKept')}
    >
      <p>
        <b className="font-semibold text-text">{role}</b>
        {proposal.label !== undefined && proposal.label !== '' && (
          <>
            {' · '}
            {proposal.label}
          </>
        )}
      </p>
      {waits && followed.ready && (
        <VersionDiff folded role={role} body={body} against={followed.against} />
      )}
    </ProposalCard>
  )
}
