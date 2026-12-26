import { useTranslation } from 'react-i18next'
import { BookPlus } from 'lucide-react'
import { startTask } from '@/lib/api/assistant'
import { selectionAction } from '@/lib/actions'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useAssistant } from '@/lib/useAssistant'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { useTaskStarted } from '@/lib/useChatLabel'

/**
 * "To the canon": the lines selected in a version, handed to the profile's
 * action about a selection, whose answer proposes facts with this work and
 * version as their source and the lines as the quote (ADR 0043). Drawn over
 * the selected lines (`LinesBar`), and only where the craft has such an action.
 */
export function ToCanonButton({
  workId,
  versionId,
  lines,
}: {
  workId: string
  versionId: string
  /** What is selected. */
  lines: string
}) {
  const { t } = useTranslation()
  const taskStarted = useTaskStarted()
  const assistant = useAssistant()
  const action = selectionAction(useProfile().config.prompts ?? [])
  const start = useAppMutation({
    mutationFn: () => startTask(workId, action?.key ?? '', { versionId, selection: lines }),
    refresh: [keys.activeTasks, keys.allChats],
    onSuccess: (started) => {
      say.info(taskStarted(started))
      assistant.open(started.chatId)
    },
  })
  if (action === undefined) return null

  return (
    <Button
      variant="icon"
      size="sm"
      title={t('canon.toCanonHint')}
      disabled={start.isPending}
      onClick={() => start.mutate()}
    >
      <BookPlus aria-hidden />
      {sayLabel(action.label)}
    </Button>
  )
}
