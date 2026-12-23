import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Star } from 'lucide-react'
import { shownChat } from '@/lib/chat'
import { formatCost } from '@/lib/format'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame, ListDetail, ListDetailBack } from '@/components/ui/frame'
import { ActionBar } from '@/features/assistant/ActionBar'
import { ChatChips, ChatRows, type ChatListProps } from '@/features/assistant/ChatList'
import { ChatView } from '@/features/assistant/ChatView'
import { SpendMeter } from '@/features/assistant/SpendMeter'
import { useChatQuestions, useChats } from '@/features/assistant/chats'
import { StarredList } from '@/features/assistant/StarredList'

interface Props {
  /** The work whose chats these are. Absent: every chat of the profile. */
  workId?: string
  /**
   * How the chats are drawn beside the conversation. `header` - chips across
   * the top, the card's tab as the mockup draws it (`#p-asst`). `side` - rows
   * down the side, for the dock, which holds every chat of the profile and
   * needs the room to say what each is about.
   */
  list: 'header' | 'side'
  /** A chat asked for by name, rather than the latest. */
  asked?: { chatId: string } | null
  /** Go to the card of a chat's work. Where it is given, a chat about a work
   * offers the way there in its menu. */
  onOpenWork?: (workId: string) => void
}

/**
 * The assistant, as one surface: a head saying which CLI answers, what the
 * open chat has cost and what the runs have cost today and this week, the
 * chats, and the open conversation.
 *
 * The dock's assistant and the card's Assistant tab are this component with
 * the list drawn two ways. Until v0.81 each laid out its own
 * list, its own rename and delete, and its own frame around `ChatView` -
 * about a hundred and fifty lines written twice, which had already drifted
 * apart: the drawer hid the conversation behind a back arrow, the tab could
 * not reach a chat about another work.
 *
 * Talks to Claude through the user's own installed CLI — their subscription,
 * their session. The rest of kilna works without it, so an absent CLI is a
 * message here, not a broken app.
 *
 * A work can carry several chats — one per question worth keeping apart — and
 * none until something is actually asked: the first message creates the chat.
 */
export function ChatSurface({ workId, list, asked = null, onOpenWork }: Props) {
  const { t } = useTranslation()
  // The chat chosen by hand, and the one this surface made last - the list is
  // refetched after the write, and until then only this knows it exists. A
  // chat named by the opening (a toast's "open") is trusted the same way.
  const [chosen, setChosen] = useState<string | null>(asked?.chatId ?? null)
  const [made, setMade] = useState<string | null>(asked?.chatId ?? null)
  const chats = useChats(workId, {
    onCreated: (chat) => {
      setMade(chat.id)
      setChosen(chat.id)
    },
    onRemoved: (id) => {
      if (chosen === id) setChosen(null)
      if (made === id) setMade(null)
    },
  })
  const { actionsOf, dialogs } = useChatQuestions(chats, { onOpenWork })
  // The starred answers in place of the chats (v0.106), and the answer one
  // of them opened the conversation on.
  const [starred, setStarred] = useState(false)
  const [focus, setFocus] = useState<string | null>(null)
  // In a dock with room for one of the two, the list rather than the chat.
  const [listing, setListing] = useState(false)
  // Asked for while it is on screen: the chat changes, and what was typed in
  // the one it already shows stays.
  const [heard, setHeard] = useState(asked)
  if (heard !== asked) {
    setHeard(asked)
    if (asked !== null) {
      setChosen(asked.chatId)
      setMade(asked.chatId)
      setStarred(false)
      setFocus(null)
      setListing(false)
    }
  }

  // The dock opened on chats still being read gave the hand to itself: there
  // was no box to write in yet. Now there is one.
  const conversationBox = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (chats.pending || document.activeElement?.hasAttribute('data-dock') !== true) return
    conversationBox.current?.querySelector('textarea')?.focus()
  }, [chats.pending])

  const open = shownChat(chats.chats, chosen, made)
  const current = chats.chats.find((chat) => chat.id === open)

  const reason = chats.status?.available === false ? (chats.status.reason ?? null) : undefined
  // With nothing to read, a composer inviting a question the machine cannot
  // answer would be the wrong thing to show: the absence is the whole screen.
  const absent = reason !== undefined && !chats.pending && chats.chats.length === 0

  const head = (
    <>
      {/* The dock names its tool itself. */}
      {list === 'header' && <h2 className="caption">{t('assistant.title')}</h2>}
      {chats.status?.version != null && (
        <span className="font-mono text-xs text-faint">{chats.status.version}</span>
      )}
      {/* The chats already had are still worth reading without the CLI -
          the drawer always let them be - so its absence is said here, over
          them, rather than in place of them. */}
      {reason !== undefined && !absent && (
        <span className="text-xs text-warn">{reason ?? t('assistant.unavailable')}</span>
      )}
      <span className="ml-auto flex items-center gap-2">
        <Button
          variant="icon"
          size="icon-sm"
          aria-pressed={starred}
          aria-label={t('assistant.starredTitle')}
          title={t('assistant.starredTitle')}
          onClick={() => {
            setStarred((was) => !was)
            setListing(!starred)
          }}
        >
          <Star aria-hidden className={starred ? 'fill-current text-accent' : undefined} />
        </Button>
        {current !== undefined && current.cost_usd > 0 && (
          <span className="text-xs text-faint">
            {t('assistant.spent', { amount: formatCost(current.cost_usd) })}
          </span>
        )}
        {/* What the runs have cost today and this week, against the week's
            budget - every chat's together (v0.107). */}
        <SpendMeter />
      </span>
    </>
  )

  if (absent) {
    return (
      <Frame head={head}>
        <EmptyState
          variant="error"
          title={t('assistant.unavailable')}
          body={reason ?? undefined}
          className="flex-1"
        />
      </Frame>
    )
  }

  const listProps: ChatListProps = {
    chats: chats.chats,
    pending: chats.pending,
    running: chats.running,
    open,
    onOpen: (chatId) => {
      setChosen(chatId)
      setFocus(null)
      setListing(false)
    },
    onCreate: () => {
      setListing(false)
      chats.create.mutate()
    },
    creating: chats.create.isPending,
    actionsOf,
  }

  const conversation = (
    <ChatView
      // A remounted conversation starts scrolled to its end; without the key
      // the list keeps the previous chat's scroll position.
      key={open ?? 'empty'}
      chatId={open}
      focus={focus}
      // A chat names its own work in the drawer; the tab's chats are all
      // about the tab's.
      workId={workId ?? current?.work_id ?? undefined}
      onChatCreated={(created) => {
        setMade(created)
        setChosen(created)
      }}
    />
  )

  const starredList = (
    <StarredList
      workId={workId}
      open={focus}
      onOpen={(answer) => {
        setChosen(answer.chat_id)
        setFocus(answer.message_id)
        setListing(false)
        // The tab has room for one of the two: the list gives way to the
        // conversation it opened. The drawer keeps both side by side.
        if (list === 'header') setStarred(false)
      }}
    />
  )

  return (
    <Frame head={head}>
      {list === 'header' ? (
        <div className="flex min-h-0 flex-1 flex-col gap-2.5">
          <ChatChips
            {...listProps}
            // The card's own AI actions, as the mockup places them: each
            // starts a task in a chat of its own, which appears among the
            // chips with its run in flight.
            aside={workId === undefined ? undefined : <ActionBar workId={workId} menu />}
          />
          {starred ? starredList : conversation}
        </div>
      ) : (
        <ListDetail
          open={!listing}
          list={starred ? starredList : <ChatRows {...listProps} />}
          detail={
            <div ref={conversationBox} className="flex min-h-0 flex-1 flex-col gap-2">
              <ListDetailBack
                label={t('assistant.chats')}
                className="self-start"
                onClick={() => setListing(true)}
              />
              {!chats.pending && conversation}
            </div>
          }
        />
      )}
      {dialogs}
    </Frame>
  )
}
