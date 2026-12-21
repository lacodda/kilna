import { useState } from 'react'

/**
 * A field's draft that follows its value when the value changes elsewhere -
 * an undo, an assistant, a write from another screen - but never over what
 * is being typed.
 *
 * Kept with `useState(value)` alone, a field read its value once: an undone
 * rename went on showing the name taken back, and leaving the field wrote
 * that name again (v0.258). The draft follows only while it still reads as
 * the value it last saw; a person who has typed since keeps their words, and
 * a save's answer arriving late does not take a letter back.
 */
export function useFollowedDraft(value: string): [string, (next: string) => void] {
  const [draft, setDraft] = useState(value)
  const [seen, setSeen] = useState(value)
  if (value !== seen) {
    setSeen(value)
    if (draft === seen) setDraft(value)
  }
  return [draft, setDraft]
}
