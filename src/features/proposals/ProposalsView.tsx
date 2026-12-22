import { useEffect } from 'react'
import { useNavigate, useParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { OpenWork } from '@/app/screens'
import { seeNotices } from '@/lib/api/notices'
import type { QueuedProposal } from '@/lib/api/types'
import { formatMoment } from '@/lib/format'
import { isUnseen, proposedWords } from '@/lib/notices'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useKeptScroll } from '@/lib/trail'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { RowButton } from '@/components/ui/list-row'
import { SkeletonList } from '@/components/ui/skeleton'
import { Loaded } from '@/components/Loaded'
import { ProposalDetail } from '@/features/proposals/ProposalDetail'

/**
 * Everything the assistants proposed and nobody has answered, from every
 * space of the machine, one after another (v1.16, ADR 0173).
 *
 * The bell says that something waits; this is where it is gone through. The
 * open one is in the address, so a notice leads straight to it. An answer
 * opens the next, so a morning's proposals are one sitting and not a chat
 * found, scrolled and left for each.
 */
export function ProposalsView({ onSelect }: { onSelect: OpenWork }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { messageId } = useParams()
  // Asked afresh on every opening, as a board asks for what waits on it.
  const queue = useQuery({ ...queries.proposalQueue(), staleTime: 0 })
  const kept = useKeptScroll('proposals')
  const waiting = queue.data ?? []
  const at = waiting.findIndex((one) => one.message_id === messageId)
  // Nothing asked for: the first, so the screen opens on work rather than on
  // a list. One asked for and answered since is said to be answered.
  const open = messageId === undefined ? waiting[0] : waiting[at]
  const spaces = new Set(waiting.map((one) => one.space_id)).size

  const go = (id: string | undefined) =>
    void navigate(id === undefined ? '/proposals' : `/proposals/${id}`, { replace: true })
  const place = open === undefined ? -1 : waiting.indexOf(open)
  const step = (by: 1 | -1) => {
    const next = waiting[place + by]
    if (next !== undefined) go(next.message_id)
  }

  // Opened here, it has been seen: the bell stops lighting for it.
  const notices = useQuery(queries.notices()).data
  const see = useAppMutation({ mutationFn: seeNotices, failure: 'toast.loadFailed' })
  const { mutate: seen } = see
  const unseen = notices?.find(
    (notice) => notice.message_id === open?.message_id && open !== undefined && isUnseen(notice),
  )
  const unseenId = unseen?.id
  const unseenAt = unseen?.at
  useEffect(() => {
    if (unseenId !== undefined && unseenAt !== undefined) seen([{ id: unseenId, at: unseenAt }])
  }, [unseenId, unseenAt, seen])

  const none = queue.data?.length === 0
  return (
    <Frame>
      {none ? (
        <EmptyState className="flex-1" title={t('proposals.none')} body={t('proposals.noneBody')} />
      ) : (
        <ListDetail
          open={messageId !== undefined && open !== undefined}
          list={
            <Pane
              label={t('nav.proposals')}
              bodyClassName="p-1.5"
              viewportRef={kept}
              head={
                <span className="text-xs text-dim">
                  {t('proposals.waiting', { count: waiting.length })}
                  {spaces > 1 && ` · ${t('proposals.everySpace')}`}
                </span>
              }
            >
              <Loaded query={queue} skeleton={<SkeletonList rows={6} />} plain>
                {(rows) => (
                  <ul data-queue className="flex flex-col gap-0.5">
                    {rows.map((one) => (
                      <li key={one.message_id}>
                        <QueueRow
                          entry={one}
                          active={one === open}
                          onOpen={() => go(one.message_id)}
                        />
                      </li>
                    ))}
                  </ul>
                )}
              </Loaded>
            </Pane>
          }
          detail={
            open !== undefined ? (
              <ProposalDetail
                key={open.message_id}
                entry={open}
                onStep={step}
                onAnswered={() => go((waiting[place + 1] ?? waiting[place - 1])?.message_id)}
                onBack={() => go(undefined)}
                onOpenWork={(id) => onSelect(id)}
              />
            ) : (
              queue.data !== undefined && (
                <EmptyState
                  className="flex-1"
                  title={t('proposals.answered')}
                  body={t('proposals.answeredBody')}
                />
              )
            )
          }
        />
      )}
    </Frame>
  )
}

function QueueRow({
  entry,
  active,
  onOpen,
}: {
  entry: QueuedProposal
  active: boolean
  onOpen: () => void
}) {
  const { t } = useTranslation()
  const kind = proposedWords(entry.kind, entry.work_id, t)
  const parts = entry.parts.join(', ')
  return (
    <RowButton
      selected={active}
      onClick={onOpen}
      description={
        <>
          {entry.about === undefined || entry.about === '' ? parts : kind}
          {entry.space !== undefined && ` · ${entry.space}`}
        </>
      }
      title={parts === '' ? undefined : parts}
      end={<time dateTime={entry.created_at}>{formatMoment(entry.created_at)}</time>}
    >
      {entry.about === undefined || entry.about === '' ? kind : entry.about}
    </RowButton>
  )
}
