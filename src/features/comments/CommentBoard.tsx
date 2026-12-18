import { useCallback, useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ClipboardPaste, Download, LoaderCircle, MessageSquareReply, Plus } from 'lucide-react'
import type {
  Comment,
  CommentProposal,
  CommentState,
  PendingCommentProposal,
} from '@/lib/api/types'
import { commentAction } from '@/lib/actions'
import { batchedKeys } from '@/lib/batches'
import { publishersOf, type Publisher } from '@/lib/publishers'
import { standingOf, type Standing } from '@/lib/comments'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { channelOfTask, commentTaskKey, isScreenshotTask } from '@/lib/tasks'
import { useDebounced } from '@/lib/useDebounced'
import { useProfile } from '@/lib/useProfile'
import { useRunningTasks } from '@/lib/useRunningTasks'
import { cn } from '@/lib/utils'
import { formatDay } from '@/lib/format'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { Input } from '@/components/ui/input'
import { RowButton } from '@/components/ui/list-row'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { SkeletonList } from '@/components/ui/skeleton'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { BatchProgress } from '@/components/BatchProgress'
import { Loaded } from '@/components/Loaded'
import { CommentDetail } from '@/features/comments/CommentDetail'
import { NewCommentDialog } from '@/features/comments/NewCommentDialog'
import { ProposedComment } from '@/features/comments/ProposedComment'
import { ReadComments } from '@/features/comments/ReadComments'
import { ScreenshotDialog } from '@/features/comments/ScreenshotDialog'
import { useEntryState, useKeptScroll } from '@/lib/trail'

interface Props {
  /** The work whose comments these are, on its card; absent is the inbox. */
  workId?: string
  selectedId: string | undefined
  onSelect: (id: string | null) => void
}

/** The states a person narrows the list to, the inbox's first. */
const STATES: CommentState[] = ['open', 'posted', 'archived']

/*
 * What a channel chip is called in its group. "All" is a chip of its own, and
 * a channel is free text, so the channels carry a prefix: one someone named
 * "all" cannot be taken for it.
 */
const ALL_CHANNELS = 'all'
const chipOf = (channel: string | undefined) =>
  channel === undefined ? ALL_CHANNELS : `channel:${channel}`
const channelOf = (chip: string | undefined) =>
  chip === undefined || chip === ALL_CHANNELS ? undefined : chip.slice('channel:'.length)

/**
 * The comments, as a list beside the open one: the inbox on the Comments
 * screen, one work's comments on its card.
 *
 * `Ctrl+V` with a picture on the clipboard, anywhere here, reads it as a
 * comment in the background; each reading comes back at the top of the list
 * to be checked and kept. That is how the comments get in — the predecessor's
 * file upload was a button nobody pressed (not one of its 121 comments kept a
 * screenshot).
 */
export function CommentBoard({ workId, selectedId, onSelect }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const { config } = useProfile()
  const reader = commentAction(config.prompts, 'comment')
  const replier = commentAction(config.prompts, 'reply')

  // Kept on the entry of the history (v0.194), as every screen's filters.
  const [channel, setChannel] = useEntryState<string | undefined>('comments.channel', undefined)
  const [state, setState] = useEntryState<CommentState>('comments.state', 'open')
  const [text, setText] = useEntryState('comments.text', '')
  const kept = useKeptScroll('comments')
  const query = useDebounced(text.trim(), 200)
  const [pasted, setPasted] = useState<File[]>([])
  const [adding, setAdding] = useState(false)
  const [hearing, setHearing] = useState<Publisher | null>(null)

  const filter = {
    work_id: workId,
    channel,
    state,
    search: query === '' ? undefined : query,
  }
  const comments = useQuery(queries.commentsMatching(filter))
  // What each state holds under the channel and the search (v0.197): the
  // numbers on the tabs, and what an empty "Open" has to say.
  const tally = useQuery(
    queries.commentStateCounts({ work_id: workId, channel, search: filter.search }),
  ).data
  const channels = useQuery(queries.commentChannels())
  const proposals = useQuery(queries.commentProposals())
  // The plugins the releases go out through that read the comments under
  // them (v0.228): the inbox reads the whole channel, a work's card does not.
  const plugins = useQuery({ ...queries.plugins(), enabled: workId === undefined })
  const readers =
    workId === undefined && plugins.data !== undefined
      ? publishersOf(config, plugins.data).filter((one) => one.offers.includes('comments'))
      : []

  // An answer arriving is the moment a reading or a draft becomes something
  // to keep: the list of what waits is asked again then, and not on a timer.
  const onEnded = useCallback(() => {
    void client.invalidateQueries({ queryKey: keys.commentProposals })
  }, [client])
  const running = useRunningTasks(onEnded)

  const known = useMemo(() => (channels.data ?? []).map(([name]) => name), [channels.data])

  // Readings of screenshots: the ones still running, and the ones done and
  // waiting. On a card, only those pasted there — the proposal names its work.
  const readings = (proposals.data ?? []).filter(
    (pending): pending is PendingCommentProposal & { proposal: CommentProposal } =>
      pending.proposal.kind === 'comment' &&
      (workId === undefined || pending.proposal.work_id === workId),
  )
  // Pictures pasted together are read as one batch, and said as one with
  // how far it is (v0.178); a picture pasted alone is its own line.
  const batches = useQuery({ ...queries.batches(), staleTime: 0 })
  const readingBatches = (batches.data ?? []).filter(
    (batch) =>
      reader !== undefined &&
      batch.of.kind === 'action' &&
      batch.of.action === reader.key &&
      batch.items.some((item) => isScreenshotTask(item.key, reader.key)),
  )
  const batched = batchedKeys(readingBatches)
  const reading =
    reader === undefined
      ? []
      : [...running].filter((key) => isScreenshotTask(key, reader.key) && !batched.has(key))
  const draftsOf = (commentId: string) =>
    (proposals.data ?? []).filter(
      (pending) => pending.proposal.kind === 'reply' && pending.proposal.comment_id === commentId,
    )

  // A picture pasted anywhere on the board. Only a picture: pasting text into
  // the reply or the search is left to the box, which is what it means there.
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      // Every picture pasted at once is one batch (v0.162): screenshots of a
      // thread come together.
      const files = Array.from(event.clipboardData?.files ?? []).filter((one) =>
        one.type.startsWith('image/'),
      )
      if (files.length === 0) return
      event.preventDefault()
      setPasted(files)
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
  }, [])

  const rows = comments.data ?? []
  const selected: Comment | undefined = rows.find((one) => one.id === selectedId)
  const filtered = channel !== undefined || query !== '' || state !== 'open'
  // Nothing at all is only said once the counts know it; nothing open over
  // answered ones is said as that, with the way to them.
  const total = tally === undefined ? undefined : tally.open + tally.posted + tally.archived
  const allDealtWith = !filtered && tally !== undefined && tally.open === 0 && total !== 0
  const nothingYet = !filtered && total === 0

  return (
    <Frame
      head={
        <>
          {/* The channels as chips, with what waits on each: the question of an
              inbox is where the unanswered ones are. */}
          {known.length > 0 && (
            <ChipGroup
              aria-label={t('comments.channel')}
              value={[chipOf(channel)]}
              onValueChange={(next) => setChannel(channelOf(next[0]))}
            >
              <Chip value={chipOf(undefined)}>{t('comments.allChannels')}</Chip>
              {(channels.data ?? []).map(([name, waiting]) => (
                <Chip key={name} value={chipOf(name)} count={waiting > 0 ? waiting : undefined}>
                  {name}
                </Chip>
              ))}
            </ChipGroup>
          )}
          {/* One state at a time, always one: the inbox is the open ones. */}
          <SegmentedControl
            aria-label={t('comments.state')}
            value={state}
            onValueChange={(next) => setState(next as CommentState)}
          >
            {STATES.map((one) => (
              <Segment key={one} value={one}>
                {t(`comments.states.${one}`)}
                {/* A space for the name read aloud, "Open 3"; the flex gap
                    is the one seen. */}
                {tally !== undefined && ' '}
                {tally !== undefined && (
                  <span className="font-mono text-xs text-dim tabular-nums">{tally[one]}</span>
                )}
              </Segment>
            ))}
          </SegmentedControl>
          <Input
            value={text}
            onChange={(event) => setText(event.target.value)}
            placeholder={t('comments.search')}
            aria-label={t('comments.search')}
            className="w-52"
          />
          <span
            className="ml-auto hidden items-center gap-1 text-xs text-faint lg:flex"
            title={t('comments.pasteHint')}
          >
            <ClipboardPaste aria-hidden className="size-3.5" />
            {t('comments.pasteShort')}
          </span>
          {readers.map((one) => (
            <Button key={one.executable} onClick={() => setHearing(one)}>
              <Download aria-hidden />
              {t('comments.platform.open', { service: one.service })}
            </Button>
          ))}
          <Button variant="primary" onClick={() => setAdding(true)}>
            <Plus aria-hidden />
            {t('comments.new')}
          </Button>
        </>
      }
    >
      <ListDetail
        open={selected !== undefined}
        list={
          <Pane
            label={t('nav.comments')}
            bodyClassName="flex flex-col gap-1.5 p-1.5"
            viewportRef={kept}
          >
            {readingBatches.map((batch) => (
              <BatchProgress
                key={batch.id}
                batch={batch}
                name={t('comments.readingBatch', {
                  count: batch.items.length,
                  channel: channelOfTask(batch.items[0]?.key ?? '') ?? '',
                })}
                className="flex flex-col gap-1.5 rounded-lg bg-soft px-2.5 py-2"
              />
            ))}
            {reading.map((key) => (
              <p
                key={key}
                className="flex items-center gap-2 rounded-lg bg-soft px-2.5 py-2 text-xs text-dim"
              >
                <LoaderCircle aria-hidden className="size-3.5 animate-spin" />
                {t('comments.readingOn', { channel: channelOfTask(key) ?? '' })}
              </p>
            ))}
            {readings.map((pending) => (
              <ProposedComment
                key={pending.message_id}
                pending={pending}
                channels={known}
                onKept={(id) => onSelect(id)}
              />
            ))}

            <Loaded
              query={comments}
              skeleton={<SkeletonList rows={6} />}
              isEmpty={(data) => data.length === 0}
              emptyState={
                <EmptyState
                  plain
                  variant={filtered ? 'filtered' : 'empty'}
                  title={
                    filtered
                      ? t('comments.noMatches')
                      : allDealtWith
                        ? t('comments.noneWaiting')
                        : t('comments.none')
                  }
                  className="p-2"
                />
              }
              plain
            >
              {() => (
                <ul className="flex flex-col gap-0.5">
                  {rows.map((comment) => (
                    <li key={comment.id}>
                      <CommentRow
                        comment={comment}
                        active={comment.id === selectedId}
                        drafting={
                          replier !== undefined &&
                          running.has(commentTaskKey(replier.key, comment.id))
                        }
                        drafted={draftsOf(comment.id).length > 0}
                        onOpen={() => onSelect(comment.id)}
                      />
                    </li>
                  ))}
                </ul>
              )}
            </Loaded>
          </Pane>
        }
        detail={
          selected !== undefined ? (
            <CommentDetail
              key={selected.id}
              comment={selected}
              channels={known}
              drafts={draftsOf(selected.id)}
              drafting={
                replier !== undefined && running.has(commentTaskKey(replier.key, selected.id))
              }
              onWork={workId !== undefined}
              onGone={() => onSelect(null)}
            />
          ) : (
            <EmptyState
              className="flex-1"
              title={
                rows.length === 0 && nothingYet
                  ? t('comments.empty')
                  : rows.length === 0 && allDealtWith
                    ? t('comments.allAnswered')
                    : t('comments.pick')
              }
              body={
                rows.length === 0 && nothingYet
                  ? t('comments.emptyBody')
                  : rows.length === 0 && allDealtWith
                    ? t('comments.allAnsweredBody', {
                        answered: tally?.posted ?? 0,
                        archived: tally?.archived ?? 0,
                      })
                    : undefined
              }
              action={
                rows.length === 0 && nothingYet ? (
                  <Button variant="primary" onClick={() => setAdding(true)}>
                    <Plus aria-hidden />
                    {t('comments.new')}
                  </Button>
                ) : rows.length === 0 && allDealtWith && (tally?.posted ?? 0) > 0 ? (
                  <Button onClick={() => setState('posted')}>{t('comments.showAnswered')}</Button>
                ) : undefined
              }
            />
          )
        }
      />

      {hearing !== null && <ReadComments publisher={hearing} onClose={() => setHearing(null)} />}
      <ScreenshotDialog
        files={pasted}
        onClose={() => setPasted([])}
        channels={known}
        channel={channel}
        workId={workId}
      />
      <NewCommentDialog
        open={adding}
        onOpenChange={setAdding}
        channels={known}
        channel={channel}
        workId={workId}
        onCreated={(id) => onSelect(id)}
      />
    </Frame>
  )
}

/** The dot a comment's standing is drawn with, here and in a song's summary. */
const STANDING_DOT: Record<Standing, string> = {
  waiting: 'bg-accent',
  drafted: 'bg-warn',
  posted: 'bg-good',
  archived: 'bg-line-2',
}

function CommentRow({
  comment,
  active,
  drafting,
  drafted,
  onOpen,
}: {
  comment: Comment
  active: boolean
  drafting: boolean
  /** A drafted reply waits to be kept. */
  drafted: boolean
  onOpen: () => void
}) {
  const { t } = useTranslation()
  const standing = standingOf(comment)
  const day = comment.commented_on === null ? null : formatDay(comment.commented_on)

  // A reply being drafted, or one drafted and waiting: a glyph beside the day,
  // with its words for a reader and for the pointer.
  const draft = drafting ? t('comments.draftingShort') : drafted ? t('comments.draftReady') : null

  // A row of the list, so a line each: who and where, then the opening of
  // what they said. The whole comment is one click away.
  return (
    <RowButton
      selected={active}
      onClick={onOpen}
      start={
        <span
          aria-hidden
          title={t(`comments.standing.${standing}`)}
          className={cn('size-1.5 rounded-full forced-datum', STANDING_DOT[standing])}
        />
      }
      description={comment.body}
      end={
        draft === null && day === null ? undefined : (
          <>
            {draft !== null && (
              <span title={draft} className="flex items-center text-accent-2">
                {drafting ? (
                  <LoaderCircle aria-hidden className="size-3 animate-spin" />
                ) : (
                  <MessageSquareReply aria-hidden className="size-3" />
                )}
                <span className="sr-only">{draft}</span>
              </span>
            )}
            {day}
          </>
        )
      }
    >
      {comment.author ?? t('comments.someone')}
      <span className="font-normal text-faint"> · {comment.channel}</span>
    </RowButton>
  )
}
