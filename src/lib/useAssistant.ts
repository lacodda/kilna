import { createContext, useContext } from 'react'

/**
 * How anything on screen opens the assistant.
 *
 * It stands in the dock (v1.29), but what opens it does not: a banner about a
 * waiting question, a toast about a finished task, a link from a card. Rather
 * than each of them reaching into the dock, they ask for this.
 *
 * `null` outside the provider, which only happens in isolated tests — callers
 * treat it as "no assistant here" rather than crashing a screen over it.
 */
export interface Assistant {
  /** Open it in the dock, on `chatId` when one is named. */
  open: (chatId?: string) => void
  /** The chat last asked for by name - a new object each time, so that the
   * same one asked for again is shown again. */
  asked: { chatId: string } | null
  /** How many runs are in flight, for the badge on the button that opens it. */
  running: number
}

export const AssistantContext = createContext<Assistant | null>(null)

const NONE: Assistant = { open: () => undefined, asked: null, running: 0 }

export function useAssistant(): Assistant {
  return useContext(AssistantContext) ?? NONE
}
