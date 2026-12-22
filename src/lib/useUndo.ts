import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import { useTranslation } from 'react-i18next'
import { lastUndoable } from '@/lib/api/undo'
import { takeBack } from '@/lib/offerUndo'
import { nameGesture } from '@/lib/undone'
import { say } from '@/lib/toast'

/**
 * Taking back the last thing that changed the workspace.
 *
 * What can be taken back is asked of the backend at the moment of the press,
 * never remembered here. Between an action and the keystroke a sweep, a second
 * window or the assistant may have written, and an offer built from a stale
 * memory would name one thing and reverse another — the backend refuses that,
 * and this asks so the refusal never has to happen.
 *
 * Deletion keeps its own toast (`announceDeleted`): it offers the undo where
 * the deletion happened, which is better than a keystroke for the gesture that
 * needs it most. Every other write offers itself back where it was made
 * (`offerUndo`); this is the second way in.
 */
export function useUndo(): { undo: () => void } {
  const client = useQueryClient()
  const { t } = useTranslation()

  const undo = useCallback(() => {
    void (async () => {
      const { undoable: offer, stoppedBy } = await lastUndoable()
      if (offer === null) {
        // Nothing happened, so it is not said in the colour of something done
        // (v0.232) - and when a change stands in the way, it is named.
        say.info(
          stoppedBy === null
            ? t('undo.nothing')
            : t('undo.stopped', { what: nameGesture(stoppedBy) }),
        )
        return
      }

      await takeBack(client, offer)
    })()
  }, [client, t])

  return { undo }
}
