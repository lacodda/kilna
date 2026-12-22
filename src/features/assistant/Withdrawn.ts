import { createContext } from 'react'

/** Why the proposal a card shows was taken back by whoever made it: null when
 *  it was not, an empty line when it did not say (v1.22). */
export const Withdrawn = createContext<string | null>(null)
