/**
 * What of the dictionary's sets panel is folded (v0.175): the whole panel,
 * down to a strip that opens it again, and each type's sets one by one. Kept
 * on this machine - a fold is how this person reads the screen, not part of
 * the space.
 */
export interface SetsFold {
  /** The panel is folded down to its strip. */
  panel: boolean
  /** The keys of the types whose sets are folded under their heading. */
  types: string[]
}

export const OPEN: SetsFold = { panel: false, types: [] }

const FOLD_KEY = 'kilna.styles.setsFold'

/** Just enough of `localStorage` to be handed a fake one in a test. */
export interface FoldStore {
  getItem: (key: string) => string | null
  setItem: (key: string, value: string) => void
}

function isFold(value: unknown): value is SetsFold {
  if (typeof value !== 'object' || value === null) return false
  const { panel, types } = value as Record<string, unknown>
  return (
    typeof panel === 'boolean' &&
    Array.isArray(types) &&
    types.every((one) => typeof one === 'string')
  )
}

export function loadFold(store: FoldStore = localStorage): SetsFold {
  try {
    const raw = store.getItem(FOLD_KEY)
    if (raw === null) return OPEN
    const parsed: unknown = JSON.parse(raw)
    return isFold(parsed) ? parsed : OPEN
  } catch {
    // A blocked store, or what another version wrote: the panel opens whole.
    return OPEN
  }
}

export function saveFold(fold: SetsFold, store: FoldStore = localStorage): void {
  try {
    store.setItem(FOLD_KEY, JSON.stringify(fold))
  } catch {
    // Storage full or blocked: the panel still folds, it just forgets.
  }
}

/** The fold with one type's sets folded or opened. */
export function withType(fold: SetsFold, type: string, folded: boolean): SetsFold {
  const rest = fold.types.filter((one) => one !== type)
  return { ...fold, types: folded ? [...rest, type] : rest }
}
