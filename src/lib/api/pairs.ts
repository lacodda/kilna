import { invoke } from '@tauri-apps/api/core'
import type { NewPairing, Pair, Places } from '@/lib/api/types'

// Which of two works is stronger, and the order it puts them in (ADR 0204).

/** The next two works of a kind to be told apart; null where no two texts of
 *  it can be held side by side. */
export const nextPair = (kind: string) => invoke<Pair | null>('next_pair', { kind })
export const answerPair = (pairing: NewPairing) => invoke<void>('answer_pair', { pairing })
/** Where the works of a kind stand by the answers. */
export const workPlaces = (kind: string) => invoke<Places>('work_places', { kind })
