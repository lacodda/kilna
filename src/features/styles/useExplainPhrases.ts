import { useTranslation } from 'react-i18next'
import { startPhrasesTask } from '@/lib/api/styles'
import type { PhraseAsked, PromptTemplate } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useAssistant } from '@/lib/useAssistant'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { isButton } from '@/lib/actions'
import { useTaskStarted } from '@/lib/useChatLabel'

/**
 * "Explain": phrases the dictionary does not know, handed to the profile's
 * action about phrases (v0.94), which answers with bricks to keep. The action
 * is found by what it is about, not by its key - a profile names its own.
 * The drawer opens on the chat, so the answer is watched arriving.
 *
 * Any number of phrases may be asked for (v0.175): the backend explains them
 * in batches, as many at once as there are free slots, the rest waiting in
 * the assistant's queue. The drawer opens on the first batch's chat.
 */
export function useExplainPhrases(composition: string | undefined) {
  const { t } = useTranslation()
  const taskStarted = useTaskStarted()
  const assistant = useAssistant()
  const action: PromptTemplate | undefined = useProfile()
    .config.prompts.filter(isButton)
    .find((prompt) => prompt.scope === 'phrases')
  const start = useAppMutation({
    mutationFn: (phrases: PhraseAsked[]) => {
      if (composition === undefined || action === undefined) {
        return Promise.reject(new Error('no action explains phrases'))
      }
      return startPhrasesTask(composition, phrases, action.key)
    },
    refresh: [keys.activeTasks, keys.allChats],
    onSuccess: (tasks) => {
      const first = tasks.started.at(0)
      if (tasks.queued > 0) {
        say.info(
          t('assistant.batchQueued', { started: tasks.started.length, queued: tasks.queued }),
        )
      } else if (tasks.started.length > 1) {
        say.info(t('phrases.batches', { count: tasks.started.length }))
      } else if (first !== undefined) {
        say.info(taskStarted(first))
      }
      if (first !== undefined) assistant.open(first.chatId)
    },
  })
  return {
    /** Absent when the profile has no action about phrases. */
    label: action === undefined ? undefined : sayLabel(action.label),
    explain: (phrases: PhraseAsked[]) => start.mutate(phrases),
    pending: start.isPending,
  }
}
