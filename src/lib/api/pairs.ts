import { invoke } from '@tauri-apps/api/core'
import type { Calibration, NewPairing, Pair, Places } from '@/lib/api/types'

// What holds a score to account: two works side by side (ADR 0204), and an old
// work scored again (ADR 0206).

/** The next two works of a kind to be told apart; null where no two texts of
 *  it can be held side by side. */
export const nextPair = (kind: string) => invoke<Pair | null>('next_pair', { kind })
export const answerPair = (pairing: NewPairing) => invoke<void>('answer_pair', { pairing })
/** Where the works of a kind stand by the answers. */
export const workPlaces = (kind: string) => invoke<Places>('work_places', { kind })

/** The old works this month asks to be scored again, and how far the marks have
 *  moved. `day` is the person's: the month is the one it falls in. */
export const scoreCalibration = (kind: string, day: string) =>
  invoke<Calibration>('score_calibration', { kind, today: day })
