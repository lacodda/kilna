import { useEffect, useRef, useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Check, Pin, Sparkles } from 'lucide-react'
import {
  applyPendingProposals,
  cancelRun,
  createChat,
  starAnswer,
  startRun,
} from '@/lib/api/assistant'
import type { Run } from '@/lib/api/types'
import { conversation, pending } from '@/lib/chat'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { clearTheWay } from '@/lib/dock'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { SkeletonList } from '@/components/ui/skeleton'
import { Pane } from '@/components/ui/frame'
import { Composer } from '@/features/assistant/Composer'
import { answerAnchor, ExchangeItem, type Inserting } from '@/features/assistant/Exchange'
import { InsertVersionDialog } from '@/features/assistant/InsertVersionDialog'
import { KeepAsNoteDialog } from '@/features/assistant/KeepAsNoteDialog'
import { WithQuestion } from '@/features/assistant/WithQuestion'

interface Props {
  /** Null when the chat does not exist yet — sending the first message creates it. */
  chatId: string | null
  /** The work the chat is about. Absent for a chat about nothing in particular. */
  workId?: string
  /** Told when the first message had to create the chat. */
  onChatCreated?: (chatId: string) => void
  /** An answer to open the conversation on rather than at its end - one
   *  picked from the starred list. */
  focus?: string | null
}

/**
 * One conversation: what was said, what a run is doing right now, and the
 * composer.
 *
 * The transcript is the spine and runs are an overlay on it — the same
 * conversation reads the same whether its runs are live, replayed, or long
 * settled into messages. A run in flight does not hold this component: it
 * belongs to its chat in the backend, and what it says arrives as events.
 *
 * The mockup's panel (`.panel.chat`): the exchange scrolls, the composer
 * stands at the foot. The exchange was a box of 384 pixels inside a tab that
 * scrolled whole until v0.78, so a long answer was read through a letterbox
 * and the composer went off the card with it.
 */
export function ChatView({ chatId, workId, onChatCreated, focus = null }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const client = useQueryClient()

  const [draft, setDraft] = useState('')
  /** What was chosen here to go with the next question. The chat keeps it once
   *  the question is sent. */
  const [told, setTold] = useState<string[] | null>(null)
  const [inserting, setInserting] = useState<Inserting | null>(null)
  /** The answer being kept as a note, or null. */
  const [keeping, setKeeping] = useState<string | null>(null)
  const bottom = useRef<HTMLDivElement>(null)

  const transcript = useQuery({
    ...queries.transcript(chatId ?? ''),
    // A proposal from outside the window - `kilna --mcp` - is heard of by
    // the notices' event (v1.11).
    enabled: chatId !== null,
  })

  // The run events' bridge lands every event on its run here, so a run reads
  // the same whether its events arrived live or were replayed from storage;
  // the fetch is for coming back to a chat that was running elsewhere.
  const runs = useQuery({
    ...queries.runs(chatId ?? ''),
    enabled: chatId !== null,
    staleTime: 0,
  })

  const ask = useAppMutation({
    mutationFn: async ({ prompt, action }: { prompt: string; action?: string }) => {
      let id = chatId
      // The first message is what brings the chat into being: a chat is a
      // conversation, and an empty one for every card ever opened is noise.
      if (id === null) {
        const chat = await createChat({ work_id: workId ?? null })
        id = chat.id
      }
      return startRun(id, prompt, action, told ?? undefined)
    },
    // The run comes back the moment the CLI is spawned; putting it in the
    // cache is what makes the question appear at once.
    // The transcript is the chat the run landed in, which may be the one it
    // just brought into being - hence refreshed by hand, from the run.
    refresh: [keys.allChats],
    onSuccess: (run) => {
      setDraft('')
      client.setQueryData<Run[]>(keys.runs(run.chat_id), (previous) => [...(previous ?? []), run])
      void client.invalidateQueries({ queryKey: keys.transcript(run.chat_id) })
      if (run.chat_id !== chatId) onChatCreated?.(run.chat_id)
    },
  })

  const items = conversation(transcript.data?.messages ?? [], runs.data ?? [])
  const going = items.flatMap((item) => (item.run?.working === true ? [item.run.id] : []))
  const waiting = pending(items)
  const first = waiting[0]?.answer

  // Every run of the chat still going; one, almost always, but nothing stops
  // a second question from being sent while the first is answered.
  const stop = useAppMutation({
    mutationFn: (ids: string[]) => Promise.all(ids.map((id) => cancelRun(id))),
  })

  // Every proposal in the chat, one click: an agent that sends a lyric, a
  // style, a score and two notes as five messages is applied as one package
  // would be. Each still lands as its own operation, so undo takes them back
  // one at a time.
  const applyAll = useMutation({
    mutationFn: () => applyPendingProposals(chatId ?? ''),
    onSuccess: (applied) => {
      say.ok(t('assistant.appliedAll', { count: applied.length }))
    },
    onError: (cause) => {
      say.failed(cause)
    },
    // Whatever was applied — all of it, or the ones before the failure —
    // moved works, versions, scores and notes; one broad refresh.
    onSettled: () => {
      void client.invalidateQueries()
    },
  })

  // A star goes on and comes off at once on the page: the transcript and the
  // starred lists are refetched from what was stored.
  const star = useAppMutation({
    mutationFn: ({ id, starred }: { id: string; starred: boolean }) => starAnswer(id, starred),
    refresh: [keys.transcript(chatId ?? ''), keys.allStarred],
  })

  useEffect(() => {
    bottom.current?.scrollIntoView({ block: 'nearest' })
  }, [items.length, going.length])

  // After the scroll to the end, so the answer asked for is what stays in view
  // - from its first line: centring the whole exchange put the middle of a
  // long rendered question on screen instead (seen on the owner's chats).
  const focusedHere = focus !== null && items.some((item) => item.answer?.id === focus)
  useEffect(() => {
    if (focusedHere && focus !== null) {
      const exchange = document.getElementById(answerAnchor(focus))
      ;(exchange?.querySelector('[data-answer]') ?? exchange)?.scrollIntoView({ block: 'start' })
    }
  }, [focus, focusedHere])

  const loading = chatId !== null && (transcript.isPending || runs.isPending)
  // An action's chat carries what its message says, and nothing is chosen.
  const chat = transcript.data?.chat
  const typed = chatId === null || (chat !== undefined && chat.action === undefined)

  return (
    <>
      <Pane
        label={t('assistant.conversation')}
        bodyClassName="flex flex-col gap-3 p-3.5"
        // What waits on the person across the whole chat, over it: one card
        // under each answer says the same thing one at a time.
        head={
          chatId !== null && first != null ? (
            <>
              <Pin aria-hidden className="size-3.5 text-accent-2" />
              <span className="text-xs text-dim">
                {t('assistant.pendingCount', { count: waiting.length })}
              </span>
              <span className="ml-auto flex gap-1.5">
                <Button
                  size="xs"
                  onClick={() => {
                    clearTheWay()
                    void navigate(`/proposals/${first.id}`)
                  }}
                >
                  <Sparkles aria-hidden />
                  {t('proposals.goThrough')}
                </Button>
                {waiting.length > 1 && (
                  <Button
                    size="xs"
                    variant="primary"
                    disabled={applyAll.isPending}
                    onClick={() => {
                      applyAll.mutate()
                    }}
                  >
                    <Check aria-hidden />
                    {t('assistant.applyAll')}
                  </Button>
                )}
              </span>
            </>
          ) : undefined
        }
        foot={
          <div className="flex w-full flex-col gap-2">
            {typed && (
              <WithQuestion
                workId={workId}
                versionId={chat?.version_id}
                told={told ?? chat?.told ?? null}
                onTold={setTold}
              />
            )}
            <Composer
              workId={workId}
              draft={draft}
              onDraft={setDraft}
              onSend={(prompt, action) => {
                ask.mutate({ prompt, action })
              }}
              sending={ask.isPending}
              working={going.length > 0}
              onStop={() => {
                stop.mutate(going)
              }}
              stopping={stop.isPending}
            />
          </div>
        }
      >
        {loading ? (
          <SkeletonList rows={2} />
        ) : items.length === 0 ? (
          // Plain, and its way out is the composer under it.
          <EmptyState plain title={t('assistant.nothingAsked')} />
        ) : (
          <ul className="flex flex-col gap-3">
            {items.map((item) => (
              <ExchangeItem
                key={item.key}
                item={item}
                workId={workId}
                from={transcript.data?.chat.version_id ?? null}
                onInsert={workId === undefined ? undefined : setInserting}
                onKeepAsNote={(body) => {
                  setKeeping(body)
                }}
                onStar={(id, starred) => {
                  star.mutate({ id, starred })
                }}
                focused={focus !== null && item.answer?.id === focus}
              />
            ))}
          </ul>
        )}
        <div ref={bottom} />
      </Pane>

      {/* A note does not need a work: a chat about nothing still produces
          answers worth keeping, and they become the workspace's notes. */}
      {keeping !== null && (
        <KeepAsNoteDialog
          open
          onOpenChange={(open) => {
            if (!open) setKeeping(null)
          }}
          body={keeping}
          workId={workId}
        />
      )}

      {/* Mounted per opening, so the role and label start fresh each time. */}
      {workId !== undefined && inserting !== null && (
        <InsertVersionDialog
          open
          onOpenChange={(open) => {
            if (!open) setInserting(null)
          }}
          workId={workId}
          {...inserting}
          from={transcript.data?.chat.version_id ?? null}
        />
      )}
    </>
  )
}
