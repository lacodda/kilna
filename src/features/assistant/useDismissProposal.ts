import { useTranslation } from 'react-i18next'
import { useQueryClient, type QueryKey } from '@tanstack/react-query'
import { dismissProposal, restoreProposal } from '@/lib/api/assistant'
import { offerOwn } from '@/lib/offerUndo'
import { useAppMutation } from '@/lib/query/useAppMutation'

/** A proposal: its message, and the space it is in when another is open. */
type Proposed = string | { message: string; space: string }

const placeOf = (one: Proposed): [string, string?] =>
  typeof one === 'string' ? [one] : [one.message, one.space]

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
    mutationFn: (one: Proposed) => dismissProposal(...placeOf(one)),
    failure: 'assistant.dismissFailed',
    refresh,
    onSuccess: (_, one) => {
      offerOwn(client, t('assistant.dismissedMark'), () => restoreProposal(...placeOf(one)))
      onDone?.()
    },
  })
}
