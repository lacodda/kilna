import { createToastManager } from '@/components/ui/toast'
import type { Skipped } from '@/lib/api/types'
import { describeSkipped } from '@/lib/batch'
import { humanError } from '@/lib/errors'

/**
 * The manager behind every toast in the app.
 *
 * Created outside React because `say` is called from plain functions - a
 * mutation's `onError`, a catch block, an event handler - none of which can
 * reach a hook. `ToastProvider` is handed this same instance, so what is
 * raised here is what the viewport renders.
 */
export const toastManager = createToastManager()

/** The toasts on screen that offer to take something back. */
const offers = new Set<string>()

/** The last thing said to be done, and how many were: what a write that
 *  offers itself back puts its button on. */
let done: { id: string; index: number } | null = null
let count = 0

/** The one line that offers a write nobody put into words. One, whatever the
 *  number of edits: ten small edits are not ten lines. */
let line: string | null = null

/**
 * The app's whole vocabulary for saying something happened.
 *
 * Failures go through `humanError`, so no raw `String(cause)` reaches a person.
 * Kept deliberately small: a toast is for something that already happened and
 * needs no decision. Anything that needs an answer is a dialog.
 */
export const say = {
  /** Done - and, on a second line, what came with it (v0.163). */
  ok: (message: string, description?: string) => {
    const id: string = toastManager.add({
      type: 'success',
      title: message,
      description,
      onRemove: () => {
        offers.delete(id)
        if (done?.id === id) done = null
      },
    })
    count += 1
    done = { id, index: count }
    return id
  },

  /** How many things have been said to be done. */
  count: () => count,

  /** Give the last thing said a way back, if it was said after `since`.
   *  Answers whether there was one. */
  undoOnLast: (since: number, undoLabel: string, onUndo: () => void): boolean => {
    if (done === null || done.index <= since) return false
    toastManager.update(done.id, { actionProps: { children: undoLabel, onClick: onUndo } })
    offers.add(done.id)
    return true
  },

  /** The line that offers the last write back, said where the one before it
   *  stood. */
  undoLine: (message: string, undoLabel: string, onUndo: () => void) => {
    const actionProps = { children: undoLabel, onClick: onUndo }
    if (line !== null) {
      toastManager.update(line, { title: message, actionProps, timeout: 5000 })
      return
    }
    const id: string = toastManager.add({
      title: message,
      actionProps,
      onRemove: () => {
        offers.delete(id)
        if (line === id) line = null
      },
    })
    line = id
    offers.add(id)
  },

  /** A failure, with the sentence derived from whatever was thrown. */
  failed: (cause: unknown) => toastManager.add({ type: 'error', title: humanError(cause) }),

  /** A failure where the headline says what we were trying to do. */
  failedTo: (what: string, cause: unknown) =>
    toastManager.add({ type: 'error', title: what, description: humanError(cause) }),

  info: (message: string) => toastManager.add({ title: message }),

  warn: (message: string, description?: string) =>
    toastManager.add({ type: 'warning', title: message, description }),

  /**
   * What a batch passed over, each with why - said after what it did, and
   * only when it passed something over.
   */
  skipped: (skipped: readonly Skipped[]) => {
    const said = describeSkipped(skipped)
    if (said !== null) toastManager.add({ type: 'warning', ...said })
  },

  /**
   * A completed action the person can take back.
   *
   * Deletion uses this rather than a confirm dialog: an undo costs one click
   * after the fact, a confirmation costs one click every time.
   */
  undoable: (
    message: string,
    undoLabel: string,
    onUndo: () => void,
    /** What came with it - a repeat near the day - said as a warning. */
    warning?: string,
  ) => {
    const id: string = toastManager.add({
      type: warning === undefined ? undefined : 'warning',
      title: message,
      description: warning,
      actionProps: { children: undoLabel, onClick: onUndo },
      onRemove: () => offers.delete(id),
    })
    offers.add(id)
    return id
  },

  /**
   * Take down every line still offering an undo.
   *
   * Called when something was taken back another way - the keystroke, or
   * another line's button: the change those lines speak of is undone, or is no
   * longer the last, and a button that would be refused is worse than none.
   */
  closeOffers: () => {
    for (const id of [...offers]) toastManager.close(id)
    offers.clear()
    line = null
  },

  /**
   * Something finished elsewhere, with a way to go and look at it.
   *
   * The same shape as `undoable` and deliberately not the same name: one takes
   * an action back, the other goes to where it landed, and a reader of the call
   * site should not have to guess which.
   */
  withAction: (message: string, label: string, onAct: () => void) =>
    toastManager.add({ title: message, actionProps: { children: label, onClick: onAct } }),

  /**
   * Something under way, said the moment it starts (v0.198), and what is to
   * follow it on a second line. Stays until `settle` says what came of it, in
   * the same place: a second of silence after a click reads as the click
   * having missed, and a toast that only arrives at the end says too late
   * what was started in the background.
   */
  pending: (message: string, description?: string): string =>
    toastManager.add({ type: 'loading', title: message, description, timeout: 0 }),

  /** What came of a `pending` toast, said where it stood. */
  settle: (
    id: string,
    outcome: {
      type: 'success' | 'warning' | 'error'
      title: string
      description?: string
      /** A way on from what came of it: back where the gesture started. */
      action?: { label: string; onAct: () => void }
    },
  ) =>
    toastManager.update(id, {
      type: outcome.type,
      title: outcome.title,
      description: outcome.description,
      // Long enough to read two lines and reach the button.
      timeout: outcome.action === undefined ? 5000 : 10000,
      actionProps:
        outcome.action === undefined
          ? undefined
          : { children: outcome.action.label, onClick: outcome.action.onAct },
    }),
}
