import { invoke } from '@tauri-apps/api/core'
import type {
  Comment,
  CommentFilter,
  CommentPatch,
  NewComment,
  PendingCommentProposal,
  StateCounts,
  ComposedTask,
  StartedBatch,
  StartedTask,
} from '@/lib/api/types'

// The audience's comments and the replies to them.

export const listComments = (filter?: CommentFilter) =>
  invoke<Comment[]>('list_comments', { filter: filter ?? null })
/** How many comments each state holds under the rest of the filter: the
 *  counts on the state tabs (v0.197). */
export const commentStateCounts = (filter?: CommentFilter) =>
  invoke<StateCounts>('comment_state_counts', { filter: filter ?? null })
/** Every channel comments came through, with how many wait on each. */
export const commentChannels = () => invoke<[string, number][]>('comment_channels')
export const createComment = (comment: NewComment) => invoke<Comment>('create_comment', { comment })
export const updateComment = (id: string, patch: CommentPatch) =>
  invoke<Comment>('update_comment', { id, patch })
/** Returns the trash entry, for the undo. */
export const deleteComment = (id: string) => invoke<string>('delete_comment', { id })
export const pendingCommentProposals = () =>
  invoke<PendingCommentProposal[]>('pending_comment_proposals')
/** Draft a reply in the background, in the voice of the comment's channel;
 *  its translations come in `language`, the window's (v0.162). */
export const startCommentTask = (id: string, action: string, language?: string) =>
  invoke<StartedTask>('start_comment_task', { id, action, language: language ?? null })
/** What drafting a reply would send, without sending it. */
export const previewCommentTask = (id: string, action: string, language: string) =>
  invoke<ComposedTask>('preview_comment_task', { id, action, language })
/** Read pasted screenshots of comments in the background, a reading per
 *  picture: as many start as there are free slots and the rest wait their
 *  turn, followed as one batch (v0.178). `today` is the person's own date,
 *  for turning "3 weeks ago" into a day. */
export const startScreenshotTasks = (args: {
  shots: readonly { bytes: Uint8Array; name: string }[]
  channel: string
  workId: string | null
  action: string
  today: string
}) =>
  invoke<StartedBatch>('start_screenshot_tasks', {
    shots: args.shots.map((shot) => ({ bytes: Array.from(shot.bytes), name: shot.name })),
    channel: args.channel,
    workId: args.workId,
    action: args.action,
    today: args.today,
  })
