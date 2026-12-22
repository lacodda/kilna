import type { QueryClient } from '@tanstack/react-query'
import i18n from '@/i18n'
import { lastUndoable, undoLast } from '@/lib/api/undo'
import type { Undoable } from '@/lib/api/types'
import { say } from '@/lib/toast'
import { nameGesture, sayUndone } from '@/lib/undone'

/**
 * Every write of the window offers itself back (v1.9.1).
 *
 * Until then a screen had to remember to: of some two hundred and fifty
 * writes a few dozen did, and dragging the edge of a stretch, dropping an
 * idea or settling a verdict looked final though Ctrl+Z would have taken any
 * of them back. So the offer is `useAppMutation`'s, and a screen says more
 * only when it has better words than the log.
 */

/** How many times a screen has spoken for its own undo. */
let announced = 0

/** Called by what offers an undo in its own words, before it does. */
export const speakingForItself = (): void => {
  announced += 1
}

/** What a write remembers from before it: to know, once it lands, what of the
 *  log and of what is on screen came after. */
export interface Before {
  at: string
  announced: number
  said: number
}

export const beforeWriting = (): Before => ({
  at: new Date().toISOString(),
  announced,
  said: say.count(),
})

/**
 * Offer the write that has just landed back, unless its screen already did.
 *
 * What there is to take back is asked of the log. A write that recorded
 * nothing - a task started, a file read - finds an older change there, or
 * none, and says nothing.
 */
export async function offerBack(client: QueryClient, before: Before): Promise<void> {
  const offer = await lastUndoable().then(
    (found) => found.undoable,
    () => null,
  )
  if (offer === null || offer.at < before.at || announced !== before.announced) return
  const undo = () => void takeBack(client, offer)
  // A screen that said what it did keeps its words, and they get the button.
  if (!say.undoOnLast(before.said, i18n.t('toast.undo'), undo)) {
    say.undoLine(i18n.t('undo.did', { what: nameGesture(offer) }), i18n.t('toast.undo'), undo)
  }
}

/** Take a gesture back, and say which. */
export async function takeBack(client: QueryClient, offer: Undoable): Promise<void> {
  try {
    const taken = await undoLast(offer.operationId)
    // Everything, rather than the areas this particular undo disturbed: an
    // undo is rare, and a list of query keys per operation kind is a second
    // copy of what each command already knows — one that would go stale
    // quietly the first time a kind was added.
    await client.invalidateQueries()
    say.closeOffers()
    say.ok(sayUndone(taken))
  } catch (cause: unknown) {
    say.failedTo(i18n.t('undo.failed'), cause)
  }
}

/**
 * Offer back what the log does not keep (v1.9.2): a proposal turned down, a
 * source of packs, a type of space. They are this machine's or a chat's, so
 * Ctrl+Z never reaches them, and the button is their only way back.
 */
export function offerOwn(client: QueryClient, message: string, restore: () => Promise<unknown>) {
  speakingForItself()
  say.undoable(message, i18n.t('toast.undo'), () => {
    restore()
      .then(() => client.invalidateQueries())
      .then(() => say.ok(i18n.t('undo.back')))
      .catch((cause: unknown) => say.failedTo(i18n.t('undo.failed'), cause))
  })
}
