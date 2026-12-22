import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Check, ChevronDown, ChevronUp, Clock, ExternalLink, MessageSquare, X } from 'lucide-react'
import type { ProposalReview, QueuedProposal } from '@/lib/api/types'
import { applyProposal } from '@/lib/api/assistant'
import { announceEdited } from '@/lib/edited'
import { sayReason } from '@/lib/errors'
import { formatMoment } from '@/lib/format'
import { proposedWords } from '@/lib/notices'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useAssistant } from '@/lib/useAssistant'
import { writesOf } from '@/lib/useApplyProposal'
import { Button } from '@/components/ui/button'
import { useCommands } from '@/components/ui/commands'
import { ListDetailBack, Pane } from '@/components/ui/frame'
import { Kbd } from '@/components/ui/kbd'
import { SkeletonList } from '@/components/ui/skeleton'
import { Loaded } from '@/components/Loaded'
import { ProposalChecklist } from '@/features/assistant/ProposalChecklist'
import { ReviewParts } from '@/features/proposals/ReviewParts'
import { useDismissProposal } from '@/features/assistant/useDismissProposal'

interface Props {
  entry: QueuedProposal
  /** Open the next one, or the one before it. */
  onStep: (by: 1 | -1) => void
  /** This one was answered: leave it for the next. */
  onAnswered: () => void
  onBack: () => void
  onOpenWork: (workId: string) => void
}

const keysOf = (review: ProposalReview | undefined): string[] =>
  (review?.parts ?? []).flatMap((part) => (part.key === undefined ? [] : [part.key]))

/**
 * One proposal, gone through: in a phrase what accepting it changes, then
 * each change as it is and as it becomes, and why.
 *
 * It is answered from here whatever space it is in (v1.16): what is accepted
 * lands in its own space, and the window stays where it is. Mounted anew for
 * each proposal, so the ticks of one never reach another.
 */
export function ProposalDetail({ entry, onStep, onAnswered, onBack, onOpenWork }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const assistant = useAssistant()
  const body = useRef<HTMLDivElement>(null)
  const { message_id: messageId, space_id: space, work_id: workId } = entry
  const here = entry.space === undefined
  const review = useQuery(queries.proposalReview(space, messageId))
  const oneOf = review.data?.one_of === true
  const every = keysOf(review.data)
  // Everything, until the person says otherwise; of several wordings of one
  // thing, the first.
  const [picked, setPicked] = useState<string[] | null>(null)
  const chosen = every.filter((key) =>
    (picked ?? (oneOf ? every.slice(0, 1) : every)).includes(key),
  )
  const whole = chosen.length === every.length

  // What was accepted here may have moved anything of the open space; what
  // was accepted elsewhere moves only the queue and the bell.
  const settled = here ? [] : [keys.pendingProposals]
  const accept = useAppMutation({
    mutationFn: () => applyProposal(messageId, whole ? undefined : { items: chosen }, space),
    refresh: settled,
    failure: 'proposals.acceptFailed',
    onSuccess: (applied) => {
      onAnswered()
      if (here) void client.invalidateQueries()
      const message = here
        ? t('proposals.accepted')
        : t('proposals.acceptedIn', { space: entry.space })
      // One undo takes back whatever it wrote, in the open space (ADR 0104).
      if (here && writesOf(applied) > 0) announceEdited({ client, message, refresh: [] })
      else say.ok(message)
      const unapplied = applied.unapplied ?? []
      if (unapplied.length > 0) say.warn(unapplied.map(sayReason).join(' '))
    },
  })
  const dismiss = useDismissProposal(
    [keys.pendingProposals, keys.transcripts, keys.comments, keys.canonProposals],
    onAnswered,
  )
  const proposed = { message: messageId, space }
  const busy = accept.isPending || dismiss.isPending
  const nothing = every.length > 0 && chosen.length === 0
  const ready = review.data !== undefined && !nothing && !busy

  // The first tick is under the hand as the proposal opens, so Space answers
  // it - unless the person is somewhere else on the screen.
  const loaded = review.data !== undefined
  useEffect(() => {
    if (!loaded) return
    const held = document.activeElement
    if (held !== null && held !== document.body && held.closest('[data-queue]') === null) return
    body.current
      ?.querySelector<HTMLElement>('[role="checkbox"], [role="radio"][data-checked]')
      ?.focus({ preventScroll: true })
  }, [loaded])

  const group = t('nav.proposals')
  useCommands([
    {
      id: 'proposal-accept',
      label: t('proposals.acceptChosen'),
      group,
      icon: <Check aria-hidden />,
      keys: 'A',
      run: () => {
        if (ready) accept.mutate()
      },
    },
    {
      id: 'proposal-dismiss',
      label: t('assistant.dismiss'),
      group,
      icon: <X aria-hidden />,
      keys: 'D',
      run: () => {
        if (!busy) dismiss.mutate(proposed)
      },
    },
    {
      id: 'proposal-next',
      label: t('proposals.next'),
      group,
      icon: <ChevronDown aria-hidden />,
      keys: 'J',
      run: () => onStep(1),
    },
    {
      id: 'proposal-previous',
      label: t('proposals.previous'),
      group,
      icon: <ChevronUp aria-hidden />,
      keys: 'K',
      run: () => onStep(-1),
    },
  ])

  const about = review.data?.about ?? entry.about ?? ''
  const why = joined(review.data)
  return (
    <Pane
      label={t('proposals.open')}
      bodyClassName="flex max-w-3xl flex-col gap-4 p-4"
      head={
        <>
          <ListDetailBack label={t('proposals.all')} onClick={onBack} />
          <span className="min-w-0 text-xs text-dim">
            {proposedWords(entry.kind, workId, t)}
            {!here && ` · ${entry.space}`}
            {' · '}
            <time dateTime={entry.created_at}>{formatMoment(entry.created_at)}</time>
          </span>
          {here && (
            <span className="ml-auto flex gap-1">
              {workId !== undefined && (
                <Button size="sm" variant="ghost" onClick={() => onOpenWork(workId)}>
                  <ExternalLink aria-hidden />
                  {t('proposals.openWork')}
                </Button>
              )}
              <Button size="sm" variant="ghost" onClick={() => assistant.open(entry.chat_id)}>
                <MessageSquare aria-hidden />
                {t('proposals.openChat')}
              </Button>
            </span>
          )}
        </>
      }
      foot={
        <>
          <Button variant="primary" disabled={!ready} onClick={() => accept.mutate()}>
            <Check aria-hidden />
            {nothing
              ? t('proposals.nothing')
              : whole || oneOf
                ? t(every.length > 1 && !oneOf ? 'proposals.acceptAll' : 'proposals.accept')
                : t('proposals.acceptSome', { n: chosen.length, total: every.length })}
            <Kbd aria-hidden className="border-on-accent/50 bg-transparent text-on-accent">
              A
            </Kbd>
          </Button>
          <Button disabled={busy} onClick={() => dismiss.mutate(proposed)}>
            <X aria-hidden />
            {t('assistant.dismiss')}
            <Kbd keys="D" aria-hidden />
          </Button>
          <Button variant="ghost" className="ml-auto" onClick={() => onStep(1)}>
            <Clock aria-hidden />
            {t('proposals.later')}
            <Kbd keys="J" aria-hidden />
          </Button>
        </>
      }
    >
      <div ref={body} className="flex flex-col gap-4">
        {about !== '' && <h2 className="text-xl font-semibold wrap-anywhere">{about}</h2>}
        <Loaded query={review} skeleton={<SkeletonList rows={4} />} plain>
          {(found) => (
            <div className="flex flex-col gap-4">
              {found.plain !== '' && <p className="whitespace-pre-line">{found.plain}</p>}
              {found.problems.length > 0 && (
                <div className="flex flex-col gap-1 rounded-lg bg-warn-soft px-3 py-2 text-sm text-warn">
                  <b className="font-semibold">{t('proposals.problems')}</b>
                  {found.problems.map((problem) => (
                    <p key={problem}>{problem}</p>
                  ))}
                </div>
              )}
              <ReviewParts
                parts={found.parts}
                chosen={chosen}
                onChoose={setPicked}
                oneOf={found.one_of}
              />
              {/* The space's rules are read in the open space only. */}
              {here && <ProposalChecklist messageId={messageId} single />}
              {why !== '' && (
                <section className="flex flex-col gap-1">
                  <h3 className="text-xs font-semibold text-dim">{t('proposals.why')}</h3>
                  <p className="selectable text-sm whitespace-pre-line">{why}</p>
                </section>
              )}
            </div>
          )}
        </Loaded>
      </div>
    </Pane>
  )
}

/** Why, and who says so. */
function joined(review: ProposalReview | undefined): string {
  if (review?.why === undefined) return ''
  return review.client === undefined ? review.why : `${review.why}\n- ${review.client}`
}
