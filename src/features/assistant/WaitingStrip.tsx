import { useTranslation } from 'react-i18next'
import { useQuery, type QueryKey } from '@tanstack/react-query'
import { applyProposal, dismissProposal } from '@/lib/api/assistant'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Button } from '@/components/ui/button'

interface Props {
  workId: string
  /** The kind of proposal the board takes. */
  kind: 'coverIdeas' | 'trials' | 'cards'
  /** Which of a work's boards, where it lays out several. */
  board?: string
  /** What the line says, by whoever proposed it. */
  title: (client: string) => string
  /** What putting them on the board says when it fails. */
  putFailed: string
  /** The board they land on. */
  refresh: QueryKey
}

/**
 * What an agent proposed for a board from outside the window: it waits here,
 * above the board, until the person puts it on or turns it down - an agent
 * only ever proposes (ADR 0018). One line for every board since v0.243; the
 * cover's, the lab's and the conception's each drew its own, and only the
 * cover's had learnt to say what the agent said beside its ideas.
 */
export function WaitingStrip({ workId, kind, board, title, putFailed, refresh }: Props) {
  const { t } = useTranslation()
  // Asked afresh whenever the board is opened, and every half minute while it
  // is, as the bell asks: an agent proposes from another process, and the
  // window hears of it only by asking - a cached "nothing" hid ideas an agent
  // had just proposed (found by the live run of v0.89).
  const pending = useQuery({
    ...queries.pendingProposals(),
    staleTime: 0,
    refetchInterval: 30_000,
  })
  const waiting = (pending.data ?? []).filter(
    (one) =>
      one.kind === kind && one.work_id === workId && (board === undefined || one.board === board),
  )
  const disturbed = [refresh, keys.pendingProposals, keys.transcripts]
  const put = useAppMutation({
    mutationFn: (messageId: string) => applyProposal(messageId),
    failure: putFailed,
    refresh: disturbed,
  })
  const dismiss = useAppMutation({
    mutationFn: (messageId: string) => dismissProposal(messageId),
    failure: 'assistant.dismissFailed',
    refresh: disturbed,
  })
  if (waiting.length === 0) return null
  return (
    <ul className="flex shrink-0 flex-col gap-1.5">
      {waiting.map((one) => (
        <li
          key={one.message_id}
          className="flex flex-wrap items-center gap-2 rounded-lg bg-info-soft px-3 py-1.5 text-xs text-info"
        >
          <b className="font-semibold">{title(one.chat_title ?? t('ideas.anAgent'))}</b>
          {/* Under the line, at its full width: the order moves the note
              there, not the markup. */}
          {one.note !== null && (
            <p className="order-last max-h-24 basis-full overflow-y-auto whitespace-pre-line text-text">
              {one.note}
            </p>
          )}
          <span className="ml-auto flex gap-1.5">
            <Button
              size="xs"
              variant="primary"
              disabled={put.isPending}
              onClick={() => put.mutate(one.message_id)}
            >
              {t('ideas.putProposed')}
            </Button>
            <Button
              size="xs"
              variant="ghost"
              disabled={dismiss.isPending}
              onClick={() => dismiss.mutate(one.message_id)}
            >
              {t('assistant.dismiss')}
            </Button>
          </span>
        </li>
      ))}
    </ul>
  )
}
