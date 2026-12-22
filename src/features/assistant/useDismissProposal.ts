import { useTranslation } from 'react-i18next'
import { useQueryClient, type QueryKey } from '@tanstack/react-query'
import { dismissProposal, restoreProposal } from '@/lib/api/assistant'
import { offerOwn } from '@/lib/offerUndo'
import { useAppMutation } from '@/lib/query/useAppMutation'

/**
 * Turn a proposal down, with the way back (v1.9.2).
 *
 * One hook for every place a proposal waits: turned down by a slip in the
 * bell, it was gone from every list and could be found only by its chat.
 */
export function useDismissProposal(refresh: readonly QueryKey[], onDone?: () => void) {
  const { t } = useTranslation()
  const client = useQueryClient()
  return useAppMutation({
    mutationFn: (messageId: string) => dismissProposal(messageId),
    failure: 'assistant.dismissFailed',
    refresh,
    onSuccess: (_, messageId) => {
      offerOwn(client, t('assistant.dismissedMark'), () => restoreProposal(messageId))
      onDone?.()
    },
  })
}
