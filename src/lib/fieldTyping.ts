/**
 * Whether the field in hand holds words that are not saved yet (v1.9.1).
 *
 * Mod+Z in a field is the field's own undo while there is something of its own
 * to take back. In one just stepped into, or just saved, the browser has
 * nothing and the key did nothing at all - right after an edit, which is when
 * it is reached for.
 *
 * Counted rather than timed: a save clears the words typed before it began,
 * and not the ones typed while it was out.
 */
let typed: number | null = null
let count = 0

/** The words typed so far, for a save to name what it saved. */
export const typedSoFar = (): number => count

/** A save landed that began when `mark` was taken. */
export function typedIsSaved(mark: number): void {
  if (typed !== null && typed <= mark) typed = null
}

/** Whether the field in hand has unsaved words of its own. */
export const isTypingUnsaved = (): boolean => typed !== null

/** Follow the fields of the window. Answers how to stop. */
export function followTyping(): () => void {
  const entered = () => {
    typed = null
  }
  const wrote = () => {
    count += 1
    typed = count
  }
  document.addEventListener('focusin', entered)
  document.addEventListener('input', wrote)
  return () => {
    document.removeEventListener('focusin', entered)
    document.removeEventListener('input', wrote)
  }
}
