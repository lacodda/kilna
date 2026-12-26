import type { Exchange } from '@/lib/chat'
import { ProposedCanon, ProposedCardPrompt } from '@/features/assistant/ProposedCanon'
import { ProposedCommentOrReply } from '@/features/assistant/ProposedCommentOrReply'
import { ProposedCoverIdeas } from '@/features/assistant/ProposedCoverIdeas'
import { ProposedCards } from '@/features/assistant/ProposedCards'
import { ProposedMonth } from '@/features/assistant/ProposedMonth'
import { ProposedMedia } from '@/features/assistant/ProposedMedia'
import { ProposedBatch } from '@/features/assistant/ProposedBatch'
import { ProposedTrials } from '@/features/assistant/ProposedTrials'
import { ProposedDiscard } from '@/features/assistant/ProposedDiscard'
import { ProposedPlaylists } from '@/features/assistant/ProposedPlaylists'
import { ProposedDescription } from '@/features/assistant/ProposedDescription'
import { ProposedNote } from '@/features/assistant/ProposedNote'
import { ProposedRelease } from '@/features/assistant/ProposedRelease'
import { ProposedScenes } from '@/features/assistant/ProposedScenes'
import { ProposedScore } from '@/features/assistant/ProposedScore'
import { ProposedVersion } from '@/features/assistant/ProposedVersion'
import { ProposedWork } from '@/features/assistant/ProposedWork'
import { ProposedNotes } from '@/features/assistant/ProposedNotes'
import { ProposedWords } from '@/features/assistant/ProposedWords'
import { ProposedBricks } from '@/features/assistant/ProposedBricks'
import { ProposedShort } from '@/features/assistant/ProposedShort'
import { ProposedStyles } from '@/features/assistant/ProposedStyles'
import { ProposedProfile } from '@/features/assistant/ProposedProfile'
import { Withdrawn } from '@/features/assistant/Withdrawn'

interface Props {
  /** The settled answer that carries the proposal. */
  answer: NonNullable<Exchange['answer']>
  /** The work the chat is on. Absent when it is about nothing: a score, a
   * version or a storyboard then has nothing to land on, and is not offered. */
  workId?: string
  /** The answer's text as the chat shows it. */
  body: string
  /** The version the chat was started on, when it was. */
  from: string | null
  /** Opens the dialog that inserts the answer as a version, for a proposed
   * version whose role or name the person wants to choose first. */
  onChooseVersion: (role: string, label: string | undefined, rewrites: string | undefined) => void
}

/**
 * The card for whatever an answer proposed - one per kind, every one of them
 * a `ProposalCard`, so each reads and answers the same way.
 */
export function Proposed(props: Props) {
  return (
    <Withdrawn value={props.answer.withdrawn}>
      <ByKind {...props} />
    </Withdrawn>
  )
}

function ByKind({ answer, workId, body, from, onChooseVersion }: Props) {
  const { id: messageId, proposal, applied } = answer
  const dismissed = answer.dismissed !== null
  if (proposal === null) return null

  switch (proposal.kind) {
    case 'score':
      return workId === undefined ? null : (
        <ProposedScore
          workId={workId}
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'version':
      return workId === undefined ? null : (
        <ProposedVersion
          workId={workId}
          messageId={messageId}
          proposal={proposal}
          body={body}
          from={from}
          applied={applied}
          dismissed={dismissed}
          onChoose={() => {
            onChooseVersion(proposal.role, proposal.label ?? undefined, proposal.from ?? undefined)
          }}
        />
      )
    case 'scenes':
      return workId === undefined ? null : (
        <ProposedScenes
          workId={workId}
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'note':
      return (
        <ProposedNote
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'work':
      return (
        <ProposedWork
          workId={workId}
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'comment':
    case 'reply':
      return (
        <ProposedCommentOrReply
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'description':
      return <ProposedDescription messageId={messageId} applied={applied} dismissed={dismissed} />
    case 'canon':
      return (
        <ProposedCanon
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'cardPrompt':
      return (
        <ProposedCardPrompt
          messageId={messageId}
          noteId={proposal.note_id}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'cardNote':
      return (
        <ProposedCardPrompt
          messageId={messageId}
          noteId={proposal.note_id}
          applied={applied}
          dismissed={dismissed}
          summary
        />
      )
    case 'coverIdeas':
      return (
        <ProposedCoverIdeas
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'discard':
      return (
        <ProposedDiscard
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'playlists':
      return (
        <ProposedPlaylists
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'month':
      return (
        <ProposedMonth
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'media':
      return (
        <ProposedMedia
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'batch':
      return (
        <ProposedBatch
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'cards':
      return (
        <ProposedCards
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'trials':
      return (
        <ProposedTrials
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'notes':
      return (
        <ProposedNotes
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'words':
      return (
        <ProposedWords
          messageId={messageId}
          proposal={proposal}
          links={answer.links}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'profile':
      return (
        <ProposedProfile
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'styles':
      return (
        <ProposedStyles
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'short':
      return (
        <ProposedShort
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'bricks':
      return (
        <ProposedBricks
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
        />
      )
    case 'release':
      return (
        <ProposedRelease
          messageId={messageId}
          proposal={proposal}
          applied={applied}
          dismissed={dismissed}
          workId={workId}
        />
      )
  }
}
