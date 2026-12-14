import { useMemo, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Plus } from 'lucide-react'
import type { ChatSummary } from '@/lib/api/types'
import { useChatLabel } from '@/lib/useChatLabel'
import { formatCost } from '@/lib/format'
import { useEntryState } from '@/lib/trail'
import { useDebounced } from '@/lib/useDebounced'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { RowButton } from '@/components/ui/list-row'
import { SkeletonList } from '@/components/ui/skeleton'
import { Pane } from '@/components/ui/frame'
import { RowContextMenu, RowMenu, type RowAction } from '@/components/RowMenu'
import { ChatMarks } from '@/features/assistant/chats'

/** What both drawings of the list are given - the same list, the same acts. */
export interface ChatListProps {
  chats: ChatSummary[]
  /** Still loading: the rows draw a skeleton rather than "no chats". */
  pending: boolean
  /** The chats with a run in flight. */
  running: ReadonlySet<string>
  /** The chat on screen. */
  open: string | null
  onOpen: (chatId: string) => void
  onCreate: () => void
  creating: boolean
  /** A chat's menu: the same list for the three dots and the right click. */
  actionsOf: (chat: ChatSummary) => RowAction[]
  /** Beside the chips, before the open chat's menu: the card's AI actions. */
  aside?: ReactNode
}

/**
 * The chats as chips across the top of the conversation - the card's tab, as
 * the mockup draws it (`#p-asst`): one chip per chat, the open one lit, a new
 * chat beside them, and the open chat's menu at the far end.
 */
export function ChatChips({
  chats,
  running,
  open,
  onOpen,
  onCreate,
  creating,
  actionsOf,
  aside,
}: ChatListProps) {
  const { t } = useTranslation()
  const chatName = useChatLabel()
  const current = chats.find((chat) => chat.id === open)

  return (
    <div className="flex shrink-0 flex-wrap items-center gap-1.5">
      {chats.length > 0 && (
        // Pressing the open chip again would let go of it in the group, and
        // "no chat" is not a chat to show, so that press is ignored.
        <ChipGroup
          aria-label={t('assistant.chats')}
          value={open === null ? [] : [open]}
          onValueChange={([next]) => {
            if (next !== undefined) onOpen(next)
          }}
        >
          {chats.map((chat) => (
            <Chip key={chat.id} value={chat.id} className="max-w-48">
              <ChatMarks chat={chat} running={running.has(chat.id)} />
              <span className="truncate">{chatName(chat)}</span>
            </Chip>
          ))}
        </ChipGroup>
      )}

      <Button variant="ghost" size="xs" disabled={creating} onClick={onCreate}>
        <Plus aria-hidden />
        {t('assistant.newChat')}
      </Button>

      <span className="ml-auto flex items-center gap-1.5">
        {aside}
        {current !== undefined && (
          <RowMenu label={t('assistant.chatMenu')} actions={actionsOf(current)} />
        )}
      </span>
    </div>
  )
}

/** A list this long is found in rather than read down (v0.197). */
const FOUND_FROM = 12

/**
 * The chats as rows down the side of the conversation - the drawer, which
 * holds every chat of the profile and so needs the room a chip row does not
 * have: each row says what its chat is about and what it has cost, and the
 * open one stays in view beside it rather than behind a back arrow.
 */
export function ChatRows({
  chats,
  pending,
  running,
  open,
  onOpen,
  onCreate,
  creating,
  actionsOf,
}: ChatListProps) {
  const { t } = useTranslation()
  const chatName = useChatLabel()
  // An agent's chat on a work is named by the work, the agent under it
  // (v0.197): every chat of the profile is here, and 196 of the owner's 1 707
  // read "claude-code" with the work in small type.
  const nameOf = (chat: ChatSummary) =>
    chat.client !== undefined && chat.work_title !== undefined ? chat.work_title : chatName(chat)
  const [text, setText] = useEntryState('assistant.chats.text', '')
  const needle = useDebounced(text.trim().toLocaleLowerCase(), 150)
  const found = useMemo(
    () =>
      needle === ''
        ? chats
        : chats.filter((chat) =>
            [chatName(chat), chat.work_title ?? '', chat.first_prompt ?? '', chat.client ?? '']
              .join(' ')
              .toLocaleLowerCase()
              .includes(needle),
          ),
    [chats, needle, chatName],
  )
  // Drawn a step at a time, as every long list is: 1 707 rows laid out at once
  // was 18 703 px before the first could be read.
  const { shown, sentinel } = useGrowingWindow(found.length, 'assistant.chats')

  return (
    <Pane
      label={t('assistant.chats')}
      bodyClassName="p-1.5"
      head={
        <>
          <span className="caption">{t('assistant.chats')}</span>
          <Button
            variant="icon"
            size="icon-sm"
            className="ml-auto"
            title={t('assistant.newChat')}
            aria-label={t('assistant.newChat')}
            disabled={creating}
            onClick={onCreate}
          >
            <Plus aria-hidden />
          </Button>
        </>
      }
    >
      {!pending && chats.length > FOUND_FROM && (
        <Input
          value={text}
          onChange={(event) => setText(event.target.value)}
          placeholder={t('assistant.findChat')}
          aria-label={t('assistant.findChat')}
          className="mb-1.5 w-full"
        />
      )}
      {pending ? (
        <SkeletonList rows={3} />
      ) : chats.length === 0 ? (
        <EmptyState plain title={t('assistant.noChatsTitle')} body={t('assistant.noChats')} />
      ) : found.length === 0 ? (
        <EmptyState plain variant="filtered" title={t('assistant.noChatFound')} />
      ) : (
        <ul className="flex flex-col gap-0.5">
          {found.slice(0, shown).map((chat) => {
            const actions = actionsOf(chat)
            const busy = running.has(chat.id)
            const waiting = chat.waiting_since !== undefined
            // What the chat is about - or, named by its work, whose it is -
            // and what it has cost, under its name.
            const byWork = chat.client !== undefined && chat.work_title !== undefined
            const about = [
              byWork ? (chat.client ?? '') : (chat.work_title ?? ''),
              chat.cost_usd > 0 ? formatCost(chat.cost_usd) : '',
            ]
              .filter((part) => part !== '')
              .join(' · ')

            return (
              <RowContextMenu
                key={chat.id}
                actions={actions}
                render={
                  <li className="flex items-center gap-1 rounded-md data-[popup-open]:bg-soft" />
                }
              >
                <RowButton
                  onClick={() => {
                    onOpen(chat.id)
                  }}
                  selected={chat.id === open}
                  className="min-w-0 flex-1"
                  // The marks only when there is one: an empty slot would
                  // still take its gap and push the title off the others.
                  start={
                    busy || waiting ? (
                      <span className="flex items-center gap-1.5">
                        <ChatMarks chat={chat} running={busy} />
                      </span>
                    ) : undefined
                  }
                  description={about === '' ? undefined : about}
                >
                  {nameOf(chat)}
                </RowButton>
                <RowMenu label={t('assistant.chatMenu')} actions={actions} />
              </RowContextMenu>
            )
          })}
          {shown < found.length && <li ref={sentinel} aria-hidden className="h-8" />}
        </ul>
      )}
    </Pane>
  )
}
