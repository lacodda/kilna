import { useSyncExternalStore } from 'react'

/**
 * Whether a conversation stands open to its technical part: the prompts kilna
 * wrote and the tools a run used (v1.17).
 *
 * Folded until the person says otherwise. On the machine and not on the
 * profile, like the density and the menu's width: how much of the workings to
 * look at is a habit of whoever sits here, not a fact of the craft.
 */
const STORAGE_KEY = 'kilna.transcriptDetail'
const CHANGED = 'kilna:transcriptDetail'

function stored(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'open'
  } catch {
    return false
  }
}

function subscribe(onChange: () => void): () => void {
  window.addEventListener(CHANGED, onChange)
  return () => window.removeEventListener(CHANGED, onChange)
}

export function useTranscriptDetail(): [boolean, (open: boolean) => void] {
  const open = useSyncExternalStore(subscribe, stored, () => false)
  const setOpen = (next: boolean) => {
    try {
      localStorage.setItem(STORAGE_KEY, next ? 'open' : 'folded')
    } catch {
      // Not kept: a line still opens by hand, one at a time.
    }
    window.dispatchEvent(new Event(CHANGED))
  }
  return [open, setOpen]
}
