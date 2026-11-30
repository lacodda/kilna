import { useEffect, useState, type ReactNode } from 'react'
import { cn } from 'dowel-ui'
import { Button } from './button'
import { spinnerVariants } from './spinner'

/*
 * SaveState.
 *
 * The quiet line beside a field that saves itself: "saving…", then a tick that
 * fades. It exists because a form without a Save button has to say what it did
 * anyway - otherwise the reader is left guessing whether their edit survived,
 * and the usual answer to that guess is to press Ctrl+S at a page that has no
 * such thing.
 *
 * Taken from kilna, where it has been in production, with the two things a
 * primitive may not keep: its words (they came from the product's i18n, and a
 * component with a string of its own cannot be translated) and its icons.
 *
 * The rules it already got right, and which are the whole reason not to write
 * this fresh:
 *
 * - **The tick decays.** One that never leaves stops meaning "just now" and
 *   becomes furniture.
 * - **Only a real save earns one.** Mounting next to an idle mutation must not
 *   flash a tick for a save that happened before the reader arrived.
 * - **A failure is not a save.** Saying "saved" underneath one is worse than
 *   silence. Since v1.2 it can also be said here: `failed`, in the product's
 *   words, with a button to try again - every product that saved as you go
 *   wrote "Not saved · Try again" beside its field by hand. It stays until the
 *   next save starts, because a failure that fades is a failure the reader
 *   missed. Without `failedLabel` it says nothing, as before: a product that
 *   announces failures in a toast keeps one announcement, not two.
 * - **The width is held.** The line sits next to a field; if it grew and shrank
 *   with its own text, the layout would twitch on every keystroke's worth of
 *   saving.
 */

/** What the indicator is showing. `idle` is invisible but still occupies its
 * width. */
export type SaveStatus = 'idle' | 'saving' | 'saved' | 'failed'

/**
 * Turns "is a mutation in flight" into the four states this shows.
 *
 * Only the tick is state: `saving` and `failed` are read straight off the
 * mutation, and the tick decays on its own.
 *
 * @param isPending whether the save is in flight right now
 * @param isError whether the save that just finished failed
 * @param linger how long the tick stays, in milliseconds
 */
export function useSaveStatus(isPending: boolean, isError = false, linger = 2000): SaveStatus {
  const [justSaved, setJustSaved] = useState(false)
  // The falling edge of a real save is the only thing worth a tick. Without
  // this, mounting beside an idle mutation would show one immediately, for a
  // save the reader was not there for.
  const [wasPending, setWasPending] = useState(isPending)

  // Adjusted during render rather than in an effect: this is state that
  // follows a prop, and `react-hooks/set-state-in-effect` is right to say so.
  if (wasPending !== isPending) {
    setWasPending(isPending)
    setJustSaved(!isPending && !isError)
  }

  useEffect(() => {
    if (!justSaved) return
    const timer = setTimeout(() => setJustSaved(false), linger)
    return () => clearTimeout(timer)
  }, [justSaved, linger])

  if (isPending) return 'saving'
  if (isError) return 'failed'
  return justSaved ? 'saved' : 'idle'
}

/* A retry, with the word for it - together or not at all, the way
 * QueryState's are: a button exists only where there is a word for it, and
 * the word is the product's. */
type Retry =
  | {
      /** Try the failed save again: a button beside the words of a failure. */
      onRetry: () => void
      /** The button's words - "Try again". Required with `onRetry`. */
      retryLabel: string
    }
  | { onRetry?: never; retryLabel?: never }

export type SaveStateProps = SaveStateOwnProps & Retry

interface SaveStateOwnProps {
  /** What to show. Usually from `useSaveStatus`. */
  status: SaveStatus
  /** What to say while saving. The product's word, in the product's language. */
  savingLabel?: ReactNode
  /** What to say once it is saved. */
  savedLabel?: ReactNode
  /** What to say when the save failed - "Not saved". Without it a failure is
   * not drawn here, for a product that says it elsewhere. */
  failedLabel?: ReactNode
  className?: string
}

/**
 * The indicator itself.
 *
 * `aria-live="polite"` rather than `assertive`: this is a background fact, and
 * interrupting someone mid-sentence to tell them a field saved is precisely
 * the kind of announcement that makes people turn a screen reader's verbosity
 * down.
 */
export function SaveState({
  status,
  savingLabel,
  savedLabel,
  failedLabel,
  onRetry,
  retryLabel,
  className,
}: SaveStateProps) {
  // A failure with no words is the product's to announce, so it draws as idle.
  const shown = status === 'failed' && failedLabel === undefined ? 'idle' : status
  const retry = shown === 'failed' && onRetry !== undefined
  const line = (
    <span
      aria-live="polite"
      className={cn(
        'inline-flex min-w-16 items-center gap-1 text-xs text-faint transition-opacity',
        // Kept in the layout when idle, so the row does not reflow around it.
        shown === 'idle' && 'opacity-0',
        // The words of a failure are in its colour, not the faint of a
        // background fact: this one asks the reader to do something.
        shown === 'failed' && 'text-bad',
        !retry && className,
      )}
    >
      {status === 'saving' && (
        <>
          {/* The ring, not `Spinner`.
            *
            * `Spinner` carries its own `role="status"` and `aria-live`, which
            * is right when it stands alone and wrong inside this: nesting one
            * live region in another gives a screen reader two things to
            * announce for one event. So the visual is reused through the
            * variants and the announcing is left to the span around it. */}
          <span aria-hidden className={cn(spinnerVariants({ size: 'sm', tone: 'current' }), 'border-r-transparent')} />
          {savingLabel}
        </>
      )}
      {status === 'saved' && (
        <>
          {/* The tick is the only place this component names a colour, and it
              names the token for "this went well" rather than a green. */}
          <svg
            viewBox="0 0 16 16"
            aria-hidden="true"
            className="size-3 text-good"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M3 8.5 6.5 12 13 4.5" />
          </svg>
          {savedLabel}
        </>
      )}
      {shown === 'failed' && (
        <>
          {/* A mark in a ring, standing where the tick would: in the token for
              "this went wrong" rather than a red. */}
          <svg
            viewBox="0 0 16 16"
            aria-hidden="true"
            className="size-3"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
          >
            <circle cx="8" cy="8" r="6.25" />
            <path d="M8 4.75v3.75M8 11.1v.15" />
          </svg>
          {failedLabel}
        </>
      )}
    </span>
  )

  if (!retry) return line

  // The button stands beside the live region rather than inside it: inside,
  // its words would be read out as part of every announcement the line makes.
  return (
    <span className={cn('inline-flex items-center gap-2', className)}>
      {line}
      <Button variant="link" className="target-min text-xs" onClick={onRetry}>
        {retryLabel}
      </Button>
    </span>
  )
}
