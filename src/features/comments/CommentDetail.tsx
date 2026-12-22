import { useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  Archive,
  ArchiveRestore,
  ArrowUpRight,
  Check,
  Copy,
  ExternalLink,
  Eye,
  LoaderCircle,
  MessageSquareReply,
  RotateCcw,
  Send,
  Trash2,
  X,
} from 'lucide-react'
import { applyProposal } from '@/lib/api/assistant'
import { deleteComment, postReply, startCommentTask, updateComment } from '@/lib/api/comments'
import { TaskPreviewDialog } from '@/features/assistant/TaskPreviewDialog'
import type { Comment, CommentPatch, PendingCommentProposal } from '@/lib/api/types'
import { commentAction } from '@/lib/actions'
import { openExternal } from '@/lib/link'
import { standingOf } from '@/lib/comments'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { announceDeleted } from '@/lib/trash'
import { hasDoors, publicationKinds, say as sayLabel, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { DatePicker } from '@/components/DatePicker'
import { Input } from '@/components/ui/input'
import { Markdown } from '@/components/Markdown'
import { SaveState, useSaveStatus } from '@/components/ui/save-state'
import { Textarea } from '@/components/ui/textarea'
import { PickWorkDialog } from '@/components/PickWorkDialog'
import { ChannelField } from '@/features/comments/ChannelField'
import { useKeptScroll } from '@/lib/trail'
import { useDismissProposal } from '@/features/assistant/useDismissProposal'
import { ConfirmAction } from '@/components/ConfirmAction'

interface Props {
  comment: Comment
  channels: string[]
  /** Drafted replies to this comment that wait to be kept, oldest first. */
  drafts: PendingCommentProposal[]
  /** Whether a reply is being drafted right now. */
  drafting: boolean
  /** Hide the work line: the comment is shown on its work's own card. */
  onWork?: boolean
  onGone: () => void
}

/**
 * One comment, open: who wrote it where and when, what they said, and the
 * reply — typed, or drafted by the assistant in the channel's voice.
 *
 * A comment typed or pasted in is answered by hand: "Copy" puts the reply on
 * the clipboard to paste where the comment is, and "Mark as answered" is the
 * person saying it went. One a publishing plugin read off its platform
 * (v0.228, ADR 0127) can be answered there from here, through that plugin,
 * on a press of its own: kilna speaks on a channel only when told to.
 */
export function CommentDetail({
  comment,
  channels,
  drafts,
  drafting,
  onWork = false,
  onGone,
}: Props) {
  const { t, i18n } = useTranslation()
  const navigate = useNavigate()
  const client = useQueryClient()
  const { config } = useProfile()
  const replier = commentAction(config.prompts, 'reply')

  // How far down the comment was read, for the way back and the rail (v0.197).
  const kept = useKeptScroll('comments.comment')
  const [reply, setReply] = useState(comment.reply ?? '')
  const [lastSaved, setLastSaved] = useState(comment.reply ?? '')
  const [editingBody, setEditingBody] = useState(false)
  const [body, setBody] = useState(comment.body)
  const [author, setAuthor] = useState(comment.author ?? '')
  const [moving, setMoving] = useState(false)
  const [channel, setChannel] = useState(comment.channel)
  const [picking, setPicking] = useState(false)
  const [previewing, setPreviewing] = useState(false)

  // A reply kept from a draft arrives from outside this box; the box follows
  // it unless something typed here is still unsaved.
  if ((comment.reply ?? '') !== lastSaved) {
    if (reply === lastSaved) setReply(comment.reply ?? '')
    setLastSaved(comment.reply ?? '')
  }

  const patch = useAppMutation({
    mutationFn: (change: CommentPatch) => updateComment(comment.id, change),
    failure: 'comments.saveFailed',
    refresh: refresh.comment,
  })
  const saved = useSaveStatus(patch.isPending, patch.isError)

  const remove = useAppMutation({
    mutationFn: () => deleteComment(comment.id),
    failure: 'comments.saveFailed',
    onSuccess: (deletionId) => {
      announceDeleted({
        client,
        deletionId,
        message: t('comments.deleted'),
        refresh: refresh.comment,
      })
      onGone()
    },
  })

  const draft = useAppMutation({
    mutationFn: async () => {
      // What is typed goes in first: the draft is written against it.
      if (reply !== (comment.reply ?? '')) {
        await updateComment(comment.id, { reply: reply.trim() === '' ? null : reply })
      }
      return startCommentTask(comment.id, replier!.key, i18n.language)
    },
    refresh: [keys.activeTasks, keys.allChats],
    onSuccess: () => {
      say.info(t('comments.drafting'))
    },
  })

  const keepDraft = useAppMutation({
    // One of three ways (v0.162) is taken as it was chosen; a plain draft whole.
    mutationFn: ({ messageId, reply }: { messageId: string; reply?: string }) =>
      applyProposal(messageId, reply === undefined ? undefined : { reply }),
    failure: 'comments.saveFailed',
    refresh: refresh.keptComment,
  })
  const dropDraft = useDismissProposal([keys.comments, keys.pendingProposals])

  const work = useQuery({
    ...queries.work(comment.work_id ?? ''),
    enabled: comment.work_id !== null && !onWork,
  })

  // A comment filed under a work that does not go out - a song, from before
  // songs stopped going out themselves (v0.86). It stays readable, and says
  // where it belongs: under the publication it was left on.
  const misfiled = work.data != null && !hasDoors(config, work.data.kind)

  const saveReply = () => {
    if (reply === (comment.reply ?? '')) return
    patch.mutate({ reply: reply.trim() === '' ? null : reply })
  }

  const copy = () => {
    navigator.clipboard.writeText(reply.trim()).then(
      () => say.ok(t('comments.copied')),
      (cause: unknown) => say.failedTo(t('comments.copyFailed'), cause),
    )
  }

  // The plugin that read this comment off its platform, when it is here and
  // posts answers: the one the comment is answered through.
  const plugins = useQuery({ ...queries.plugins(), enabled: comment.source !== null })
  const poster =
    comment.source === null || comment.remote_id === null
      ? undefined
      : plugins.data?.find(
          (one) =>
            one.executable === comment.source &&
            one.usable &&
            one.enabled &&
            (one.manifest?.publish?.offers ?? []).includes('reply'),
        )
  const service = poster?.manifest?.publish?.service ?? ''
  const post = useAppMutation({
    mutationFn: async () => {
      // What is typed goes up: the box as it stands, kept first.
      if (reply !== (comment.reply ?? '')) {
        await updateComment(comment.id, { reply: reply.trim() === '' ? null : reply })
      }
      return postReply(comment.id, crypto.randomUUID())
    },
    failure: 'comments.platform.postFailed',
    refresh: [...refresh.comment, keys.pluginQuotas],
    onSuccess: () => say.ok(t('comments.platform.posted', { service })),
  })

  const [posting, setPosting] = useState(false)
  const standing = standingOf(comment)
  const busy = drafting || draft.isPending

  return (
    <section className="flex min-h-0 flex-1 flex-col overflow-hidden ring-in rounded-lg border border-line bg-raise">
      <header className="flex shrink-0 flex-wrap items-center gap-2 border-b border-line px-3 py-2">
        <Input
          value={author}
          onChange={(event) => setAuthor(event.target.value)}
          onBlur={() => {
            if (author.trim() !== (comment.author ?? '')) {
              patch.mutate({ author: author.trim() === '' ? null : author.trim() })
            }
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter') event.currentTarget.blur()
          }}
          placeholder={t('comments.authorPlaceholder')}
          aria-label={t('comments.author')}
          className="min-w-32 flex-1 border-transparent bg-transparent px-1.5 text-sm font-semibold hover:border-line focus:border-line"
        />
        <SaveState savingLabel={t('save.saving')} savedLabel={t('save.saved')} status={saved} />
        {/* The channel is the switch for moving it: on while the field that
            moves it is open. */}
        <Chip pressed={moving} onPressedChange={setMoving} title={t('comments.moveChannel')}>
          {comment.channel}
        </Chip>
        <DatePicker
          value={comment.commented_on ?? ''}
          onChange={(next) => patch.mutate({ commented_on: next === '' ? null : next })}
          placeholder={t('comments.dayPlaceholder')}
          aria-label={t('comments.day')}
          className="w-32"
        />
        {comment.url !== null && (
          <Button
            size="icon-sm"
            variant="icon"
            title={t('comments.platform.openThere')}
            aria-label={t('comments.platform.openThere')}
            onClick={() => void openExternal(comment.url ?? '')}
          >
            <ExternalLink aria-hidden />
          </Button>
        )}
        <Button
          size="icon-sm"
          variant="danger"
          title={t('comments.delete')}
          aria-label={t('comments.delete')}
          disabled={remove.isPending}
          onClick={() => remove.mutate()}
        >
          <Trash2 aria-hidden />
        </Button>
      </header>

      {moving && (
        <div className="flex shrink-0 flex-col gap-2 border-b border-line bg-soft px-3 py-2">
          <ChannelField value={channel} onChange={setChannel} known={channels} autoFocus />
          <div className="flex justify-end gap-1.5">
            <Button size="sm" onClick={() => setMoving(false)}>
              {t('dialog.cancel')}
            </Button>
            <Button
              size="sm"
              variant="primary"
              disabled={channel.trim() === '' || channel.trim() === comment.channel}
              onClick={() => {
                patch.mutate({ channel: channel.trim() })
                setMoving(false)
              }}
            >
              {t('comments.move')}
            </Button>
          </div>
        </div>
      )}

      {!onWork && (
        <div className="flex shrink-0 items-center gap-1.5 border-b border-line px-3 py-1.5 text-xs text-dim">
          {comment.work_id === null ? (
            <Button variant="link" onClick={() => setPicking(true)}>
              {t('comments.attach')}
            </Button>
          ) : (
            <>
              <Button
                variant="link"
                className="min-w-0"
                onClick={() => void navigate(`/works/${comment.work_id ?? ''}/comments`)}
              >
                <span className="truncate">{work.data?.title ?? '…'}</span>
                <ArrowUpRight aria-hidden />
              </Button>
              <Button
                size="icon-xs"
                variant="icon"
                title={t('comments.detach')}
                aria-label={t('comments.detach')}
                onClick={() => patch.mutate({ work_id: null })}
              >
                <X aria-hidden />
              </Button>
            </>
          )}
        </div>
      )}

      {!onWork && misfiled && (
        <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-line bg-warn-soft px-3 py-1.5 text-xs text-warn">
          <span className="min-w-0 flex-1">
            {t('comments.notAPublication', { title: work.data?.title ?? '' })}
          </span>
          <Button size="xs" onClick={() => setPicking(true)}>
            {t('comments.moveToPublication')}
          </Button>
        </div>
      )}

      <div ref={kept} className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
        {/* What they said. Read as they wrote it; a click corrects a
            misreading, the one edit a comment usually needs. */}
        {editingBody ? (
          <Textarea
            autoFocus
            autoResize
            maxRows={16}
            value={body}
            onChange={(event) => setBody(event.target.value)}
            onBlur={() => {
              setEditingBody(false)
              if (body.trim() !== '' && body.trim() !== comment.body) {
                patch.mutate({ body: body.trim() })
              } else {
                setBody(comment.body)
              }
            }}
            aria-label={t('comments.body')}
            className="text-sm"
          />
        ) : (
          <blockquote
            className="cursor-text border-l-2 border-line-2 pl-3"
            onClick={() => setEditingBody(true)}
            title={t('comments.editBody')}
          >
            <Markdown body={comment.body} className="text-sm" />
          </blockquote>
        )}

        <div className="flex flex-col gap-2">
          <div className="flex items-center gap-2">
            <span className="caption">{t('comments.reply')}</span>
            <span
              className={cn(
                'rounded-full px-2 py-px text-2xs',
                standing === 'posted' && 'bg-good-soft text-good',
                standing === 'drafted' && 'bg-warn-soft text-warn',
                standing === 'waiting' && 'bg-accent-soft text-accent-2',
                standing === 'archived' && 'bg-soft text-faint',
              )}
            >
              {t(`comments.standing.${standing}`)}
            </span>
          </div>
          <Textarea
            autoResize
            maxRows={14}
            rows={3}
            value={reply}
            onChange={(event) => setReply(event.target.value)}
            onBlur={saveReply}
            placeholder={t('comments.replyPlaceholder')}
            aria-label={t('comments.reply')}
            className="text-sm"
          />

          {/* Drafts the assistant wrote, each kept or dropped on its own:
              keeping one puts it in the box above, where it can still be
              changed before it is posted. */}
          {drafts.map((pending) => (
            <div
              key={pending.message_id}
              className="flex flex-col gap-2 rounded-lg border border-accent/40 bg-accent-soft/40 p-2.5"
            >
              <p className="text-xs font-medium text-accent-2">{t('comments.draftReady')}</p>
              {pending.proposal.kind === 'reply' && (pending.proposal.variants ?? []).length > 0 ? (
                // Three ways to answer (v0.162): each in the commenter's
                // language with its translation, and one taken on a press.
                <div className="flex flex-col gap-1.5">
                  {pending.proposal.translation !== undefined && (
                    <p className="text-xs text-dim">
                      {t('replies.comment')} {pending.proposal.translation}
                    </p>
                  )}
                  {pending.proposal.context !== undefined && (
                    <p className="text-xs text-dim">
                      {t('replies.context')} {pending.proposal.context}
                    </p>
                  )}
                  {(pending.proposal.variants ?? []).map((variant, index) => (
                    <div
                      key={`${String(index)}:${variant.reply}`}
                      className="flex items-start gap-2 rounded-md border border-line px-2.5 py-1.5"
                    >
                      <span className="flex min-w-0 flex-1 flex-col">
                        <span className="selectable text-sm whitespace-pre-wrap">
                          {variant.reply}
                        </span>
                        {variant.translation !== undefined && (
                          <span className="text-xs text-dim">{variant.translation}</span>
                        )}
                      </span>
                      <Button
                        size="sm"
                        variant="soft"
                        disabled={keepDraft.isPending}
                        onClick={() =>
                          keepDraft.mutate({ messageId: pending.message_id, reply: variant.reply })
                        }
                      >
                        {t('replies.useThis')}
                      </Button>
                    </div>
                  ))}
                </div>
              ) : (
                <p className="selectable text-sm whitespace-pre-wrap">{pending.body}</p>
              )}
              <div className="flex justify-end gap-1.5">
                <Button
                  size="sm"
                  disabled={dropDraft.isPending}
                  onClick={() => dropDraft.mutate(pending.message_id)}
                >
                  <X aria-hidden />
                  {t('comments.discard')}
                </Button>
                <Button
                  size="sm"
                  variant="primary"
                  disabled={keepDraft.isPending}
                  onClick={() => keepDraft.mutate({ messageId: pending.message_id })}
                >
                  <Check aria-hidden />
                  {t('comments.useDraft')}
                </Button>
              </div>
            </div>
          ))}

          <div className="flex flex-wrap items-center gap-1.5">
            {replier !== undefined && comment.state !== 'archived' && (
              <Button size="sm" disabled={busy} onClick={() => draft.mutate()}>
                {busy ? (
                  <LoaderCircle aria-hidden className="animate-spin" />
                ) : (
                  <MessageSquareReply aria-hidden />
                )}
                {busy ? t('comments.draftingShort') : t('comments.draft')}
              </Button>
            )}
            {/* What the draft would be asked, before it is asked - as a
                work's action is read before it runs. */}
            {replier !== undefined && comment.state !== 'archived' && (
              <Button
                variant="icon"
                size="icon-sm"
                title={t('assistant.previewTask', { label: sayLabel(replier.label) })}
                aria-label={t('assistant.previewTask', { label: sayLabel(replier.label) })}
                disabled={busy}
                onClick={() => setPreviewing(true)}
              >
                <Eye aria-hidden />
              </Button>
            )}
            {previewing && replier !== undefined && (
              <TaskPreviewDialog
                open
                onOpenChange={setPreviewing}
                target={{ on: 'comment', id: comment.id }}
                action={replier}
                // What is typed goes in first: the draft is written against it.
                before={async () => {
                  if (reply !== (comment.reply ?? '')) {
                    await updateComment(comment.id, {
                      reply: reply.trim() === '' ? null : reply,
                    })
                  }
                }}
                onStarted={() => {
                  setPreviewing(false)
                  say.info(t('comments.drafting'))
                }}
              />
            )}
            <Button size="sm" disabled={reply.trim() === ''} onClick={copy}>
              <Copy aria-hidden />
              {t('comments.copy')}
            </Button>
            {/* What is done with the comment wraps as one group, kept at the
                right: a narrow detail used to drop the post button alone
                onto a line of its own at the left (v0.229). */}
            <div className="ml-auto flex flex-wrap items-center justify-end gap-1.5">
              {comment.state === 'open' && (
                <>
                  <Button
                    size="sm"
                    onClick={() => patch.mutate({ state: 'archived' })}
                    title={t('comments.archiveHint')}
                  >
                    <Archive aria-hidden />
                    {t('comments.archive')}
                  </Button>
                  <Button
                    size="sm"
                    variant={poster === undefined ? 'primary' : undefined}
                    disabled={post.isPending}
                    onClick={() =>
                      // One write: the reply as it stands and the word that it
                      // went, so neither overtakes the other.
                      patch.mutate({
                        state: 'posted',
                        ...(reply !== (comment.reply ?? '')
                          ? { reply: reply.trim() === '' ? null : reply }
                          : {}),
                      })
                    }
                    title={t('comments.postedHint')}
                  >
                    {poster === undefined ? <Send aria-hidden /> : <Check aria-hidden />}
                    {t('comments.markPosted')}
                  </Button>
                  {poster !== undefined && (
                    <Button
                      size="sm"
                      variant="primary"
                      disabled={reply.trim() === '' || post.isPending}
                      onClick={() => setPosting(true)}
                      title={t('comments.platform.postHint', { service })}
                    >
                      {post.isPending ? (
                        <LoaderCircle aria-hidden className="animate-spin" />
                      ) : (
                        <Send aria-hidden />
                      )}
                      {post.isPending
                        ? t('comments.platform.posting')
                        : t('comments.platform.post', { service })}
                    </Button>
                  )}
                </>
              )}
              {comment.state === 'posted' && (
                <Button size="sm" onClick={() => patch.mutate({ state: 'open' })}>
                  <RotateCcw aria-hidden />
                  {t('comments.reopen')}
                </Button>
              )}
              {comment.state === 'archived' && (
                <Button size="sm" onClick={() => patch.mutate({ state: 'open' })}>
                  <ArchiveRestore aria-hidden />
                  {t('comments.unarchive')}
                </Button>
              )}
            </div>
          </div>
        </div>
      </div>

      <PickWorkDialog
        open={picking}
        onOpenChange={setPicking}
        title={t('comments.pickWorkTitle')}
        // Comments are left under what goes out, never under a song.
        kinds={publicationKinds(config).map((kind) => kind.key)}
        onPick={(picked) => patch.mutate({ work_id: picked.work_id })}
      />
      <ConfirmAction
        open={posting}
        onOpenChange={setPosting}
        title={t('comments.platform.sure', { service })}
        description={t('comments.platform.sureBody', { service })}
        actionLabel={t('comments.platform.post', { service })}
        onConfirm={() => {
          setPosting(false)
          post.mutate()
        }}
      />
    </section>
  )
}
