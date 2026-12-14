import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { Applied, ProfileChange, ProfileProposal } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { cn } from '@/lib/utils'
import { Checkbox } from '@/components/ui/checkbox'
import { LineDiff } from '@/components/LineDiff'
import { ProposalCard } from '@/features/assistant/ProposalCard'

interface Props {
  messageId: string
  proposal: ProfileProposal
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
}

/** The key an apply names the `index`-th change by. */
const itemOf = (index: number) => `change:${String(index)}`

/**
 * Changes of the profile an agent proposed, a piece at a time (v0.187, ADR
 * 0107): a skill's method, the rhythm's hours, a mark.
 *
 * Change by change, each with a box to leave it out, and each read line by
 * line against the piece as it stood when proposed - a method is markdown
 * revised by the line, a list is read as the profile keeps it. What is kept
 * is one edit of the profile, the same the editor makes, so one undo takes
 * it back; a piece changed in the window meanwhile refuses the card rather
 * than quietly undoing that change.
 */
export function ProposedProfile({ messageId, proposal, applied, dismissed }: Props) {
  const { t } = useTranslation()
  const all = proposal.changes.map((_, index) => itemOf(index))
  const [chosen, setChosen] = useState<string[]>(all)
  const answered = applied !== null || dismissed

  const keep = useApplyProposal({
    messageId,
    message: t('assistant.profileKept'),
    refresh: [...refresh.profile, keys.pendingProposals],
  })

  const toggle = (item: string, on: boolean) =>
    setChosen(on ? [...chosen, item] : chosen.filter((one) => one !== item))

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.proposedProfile')}
      figure={answered ? undefined : String(chosen.length)}
      applied={applied}
      dismissed={dismissed}
      applyLabel={
        chosen.length === all.length
          ? t('assistant.keepNotesAll')
          : t('assistant.keepNotes', { n: chosen.length })
      }
      applying={keep.isPending || chosen.length === 0}
      // Whole when every box is ticked, as notes are kept.
      onApply={() => keep.mutate(chosen.length === all.length ? undefined : { items: chosen })}
      appliedLabel={t('assistant.notesKeptMark', {
        count: applied?.profile_changes?.length ?? 0,
      })}
    >
      <ul className="flex flex-col gap-3 text-xs">
        {proposal.changes.map((change, index) => {
          const item = itemOf(index)
          // Once kept, a change that was left out is struck through, as the
          // changes of a work are.
          const left = applied !== null && !(applied.profile_changes ?? []).includes(index)
          return (
            <li key={item} className="flex items-start gap-2">
              {!answered && (
                <Checkbox
                  checked={chosen.includes(item)}
                  onCheckedChange={(on) => toggle(item, on)}
                  aria-label={t('assistant.keepProfileChange', { path: change.path })}
                  className="mt-0.5"
                />
              )}
              <OneChange change={change} left={left} />
            </li>
          )
        })}
      </ul>
    </ProposalCard>
  )
}

/** A piece as text to compare: a string as it is - a method is markdown -
 * anything else as the profile keeps it, laid out a field to a line. */
export function textOf(value: unknown): string {
  if (typeof value === 'string') return value
  return JSON.stringify(value, null, 2)
}

/** One change: the piece's path, then what it was against what it becomes -
 * or, for a piece added or taken out, the one side there is. */
function OneChange({ change, left }: { change: ProfileChange; left: boolean }) {
  const { t } = useTranslation()
  const was = change.was === undefined ? undefined : textOf(change.was)
  const becomes = change.becomes === undefined ? undefined : textOf(change.becomes)
  return (
    <span className="flex min-w-0 flex-1 flex-col gap-1">
      <span className="flex flex-wrap items-baseline gap-x-2">
        <code
          className={cn(
            'selectable font-mono text-sm',
            left ? 'text-faint line-through' : 'text-text',
          )}
        >
          {change.path}
        </code>
        {was === undefined && <span className="text-good">{t('assistant.profileAdded')}</span>}
        {becomes === undefined && (
          <span className="text-bad">{t('assistant.profileTakenOut')}</span>
        )}
      </span>
      {!left && <LineDiff was={was ?? ''} becomes={becomes ?? ''} />}
    </span>
  )
}
