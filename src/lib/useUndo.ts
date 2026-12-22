import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import { useTranslation } from 'react-i18next'
import { lastUndoable, lastUndone } from '@/lib/api/undo'
import { doAgain, takeBack } from '@/lib/offerUndo'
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
export function useUndo(): { undo: () => void; redo: () => void } {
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

  // The same bargain the other way (v1.9.3): what was taken back last, until
  // something new is done.
  const redo = useCallback(() => {
    void (async () => {
      const offer = await lastUndone()
      if (offer === null) say.info(t('undo.redoNothing'))
      else await doAgain(client, offer)
    })()
  }, [client, t])

  return { undo, redo }
}
