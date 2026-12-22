import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { save } from '@tauri-apps/plugin-dialog'
import { ArrowUpRight, FileDown, MessageCircleQuestion, Pencil, Trash2 } from 'lucide-react'
import { createChat, deleteChat, renameChat } from '@/lib/api/assistant'
import { chatMarkdown, writeTextFile } from '@/lib/api/data'
import type { Chat, ChatSummary } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { PromptDialog } from '@/components/AppDialog'
import { ConfirmAction } from '@/components/ConfirmAction'
import type { RowAction } from '@/components/RowMenu'

/*
 * The chats, as both places that list them read them: the drawer from the
 * title bar holds every chat of the profile, a card's Assistant tab holds its
 * work's. Until v0.77 each wrote the same queries, the same three writes and
 * the same two dialogs for itself; since v0.81 both are one `ChatSurface`,
 * and what differs is only how the list is drawn - rows down the side of the
 * drawer, chips across the top of the tab (`ChatList`).
 */

/**
 * The chats about `workId` - every chat of the profile when it is absent -
 * with whether the CLI is there, which of them are running, and the writes
 * that make, rename and delete one.
 */
export function useChats(
  workId: string | undefined,
  {
    onCreated,
    onRemoved,
  }: { onCreated?: (chat: Chat) => void; onRemoved?: (chatId: string) => void } = {},
) {
  const status = useQuery({
    ...queries.assistantStatus(),
    // Installing the CLI mid-session is rare; asking once a minute is plenty.
    staleTime: 60_000,
  })
  const summaries = useQuery({
    ...queries.chats(workId),
    // A chat an agent opened from outside the window (`kilna --mcp`) shows
    // up while the list is open, not on the next visit.
    refetchInterval: 30_000,
  })
  // Kept current by the run events' bridge on every run's start and end.
  const active = useQuery({ ...queries.activeRuns(), staleTime: 0 })

  const create = useAppMutation({
    mutationFn: () => createChat({ work_id: workId }),
    refresh: [keys.allChats],
    onSuccess: (chat) => onCreated?.(chat),
  })
  const rename = useAppMutation({
    mutationFn: ({ id, title }: { id: string; title: string | null }) => renameChat(id, title),
    refresh: [keys.allChats],
  })
  const remove = useAppMutation({
    mutationFn: (id: string) => deleteChat(id),
    refresh: [keys.allChats],
    onSuccess: (_, id) => onRemoved?.(id),
  })

  return {
    status: status.data,
    chats: summaries.data ?? [],
    pending: summaries.isPending,
    running: new Set(active.data ?? []),
    create,
    rename,
    remove,
  }
}

/** What a chat is doing, beside its name: a run in flight, a question waiting. */
export function ChatMarks({ chat, running }: { chat: ChatSummary; running: boolean }) {
  const { t } = useTranslation()
  return (
    <>
      {running && (
        <span
          aria-hidden
          className="size-1.5 shrink-0 animate-pulse rounded-full bg-accent forced-datum"
        />
      )}
      {/* A question waiting in a chat you are not looking at is the thing
          this mark exists for; a run in flight already pulses. */}
      {chat.waiting_since !== undefined && (
        <MessageCircleQuestion
          aria-label={t('assistant.waitingMark')}
          className="size-3.5 shrink-0 text-accent-2"
        />
      )}
    </>
  )
}

/**
 * A chat saved as Markdown where the person picks (v0.106): the page the
 * workspace's export writes for it, under the name it has there - one writer
 * in the backend for both.
 */
async function saveChatAsMarkdown(chatId: string, saved: (path: string) => string): Promise<void> {
  try {
    const page = await chatMarkdown(chatId)
    const path = await save({
      defaultPath: page.fileName,
      filters: [{ name: 'Markdown', extensions: ['md'] }],
    })
    if (path === null) return
    await writeTextFile(path, page.markdown)
    say.ok(saved(path))
  } catch (cause) {
    say.failed(cause)
  }
}

/**
 * Renaming a chat and deleting one, as the menus of both lists ask for them.
 * `actionsOf(chat)` is the menu - one list for the three dots and the right
 * click, and for the chips and the rows alike, so neither can offer what the
 * other does not - and `dialogs` the questions its items open. `onOpenWork`,
 * where it is given, adds the way to the chat's work: the drawer holds chats
 * about every work, the card's tab only its own.
 */
export function useChatQuestions(
  chats: ReturnType<typeof useChats>,
  { onOpenWork }: { onOpenWork?: (workId: string) => void } = {},
) {
  const { t } = useTranslation()
  const [renaming, setRenaming] = useState<ChatSummary | null>(null)
  const [removing, setRemoving] = useState<string | null>(null)

  const dialogs = (
    <>
      <PromptDialog
        open={renaming !== null}
        onOpenChange={(next) => {
          if (!next) setRenaming(null)
        }}
        title={t('assistant.renameTitle')}
        label={t('assistant.renameLabel')}
        initialValue={renaming?.title ?? ''}
        confirmLabel={t('dialog.save')}
        onSubmit={(value) => {
          if (renaming !== null) chats.rename.mutate({ id: renaming.id, title: value })
        }}
      />

      {/* A chat is deleted for good - it does not go to the trash - so this
          is a question that cannot be taken back, asked the way the app asks
          those: no dismissal by a stray click, the verb in the danger tone. */}
      <ConfirmAction
        open={removing !== null}
        onOpenChange={(next) => {
          if (!next) setRemoving(null)
        }}
        title={t('assistant.deleteTitle')}
        description={t('assistant.deleteBody')}
        actionLabel={t('assistant.delete')}
        pending={chats.remove.isPending}
        onConfirm={() => {
          if (removing !== null) chats.remove.mutate(removing)
          setRemoving(null)
        }}
      />
    </>
  )

  const actionsOf = (chat: ChatSummary): RowAction[] => {
    const work = chat.work_id
    const toWork: RowAction[] =
      onOpenWork === undefined || work === null
        ? []
        : [
            {
              key: 'work',
              icon: ArrowUpRight,
              label: t('assistant.openWork'),
              onSelect: () => onOpenWork(work),
            },
          ]
    return [
      ...toWork,
      {
        key: 'rename',
        icon: Pencil,
        label: t('assistant.rename'),
        onSelect: () => setRenaming(chat),
      },
      {
        key: 'markdown',
        icon: FileDown,
        label: t('assistant.saveMarkdown'),
        onSelect: () => {
          void saveChatAsMarkdown(chat.id, (path) => t('calendar.files.saved', { path }))
        },
      },
      {
        key: 'delete',
        icon: Trash2,
        label: t('assistant.delete'),
        tone: 'danger',
        onSelect: () => setRemoving(chat.id),
      },
    ]
  }

  return { actionsOf, dialogs }
}
