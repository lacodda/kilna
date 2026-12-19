import type { CoverIdea } from '@/lib/api/types'

/**
 * Which ideas of a board are new to the person looking at it (v0.89), kept on
 * this machine since v0.242: the badge used to live as long as the window,
 * and only over ideas that landed while the board was open - ideas written
 * behind another screen, or the evening before, came without it.
 *
 * What is kept is the last look: how far the board had been seen, and the
 * ideas that arrived last. An idea stays new until it is judged or until
 * later ones arrive. On the machine and not in the space, as every other
 * "what have I looked at" is: another machine has not looked.
 */
export interface BoardLook {
  /** The newest idea seen, by the moment it was put on the board. */
  upto: string
  /** The ideas that arrived after the look before. */
  fresh: string[]
}

/** Just enough of `localStorage` to be handed a fake one. */
type LookStore = Pick<Storage, 'getItem' | 'setItem'>

const STORAGE_KEY = 'kilna.cover.boards'

/** How many boards are remembered: the ones looked at last. */
const MOST_BOARDS = 200

/**
 * The look at a board as it stands now, after the look before. A board never
 * looked at marks nothing: a badge on every card says nothing. The person's
 * own idea and a neighbour's cover are there because the person put them
 * there, and are never new.
 */
export function lookedAt(before: BoardLook | undefined, ideas: readonly CoverIdea[]): BoardLook {
  const upto = ideas.reduce(
    (latest, idea) => (idea.created_at > latest ? idea.created_at : latest),
    before?.upto ?? '',
  )
  if (before === undefined) return { upto, fresh: [] }
  const arrived = ideas
    .filter((idea) => idea.source === 'ai' || idea.source === 'refined')
    .filter((idea) => idea.created_at > before.upto)
    .map((idea) => idea.id)
  return { upto, fresh: arrived.length > 0 ? arrived : before.fresh }
}

/** Every look kept - none when nothing was, or what was kept is broken. */
function stored(store: LookStore): Record<string, BoardLook> {
  try {
    const parsed: unknown = JSON.parse(store.getItem(STORAGE_KEY) ?? '{}')
    if (typeof parsed !== 'object' || parsed === null) return {}
    return Object.fromEntries(
      Object.entries(parsed as Record<string, Partial<BoardLook> | null>).filter(
        (entry): entry is [string, BoardLook] =>
          typeof entry[1]?.upto === 'string' && Array.isArray(entry[1].fresh),
      ),
    )
  } catch {
    return {}
  }
}

/** The last look at a publication's board. */
export function lastLook(workId: string, store: LookStore = localStorage): BoardLook | undefined {
  return stored(store)[workId]
}

/** Keep a look; the board looked at last goes to the end, and the oldest
 *  fall off. */
export function keepLook(workId: string, look: BoardLook, store: LookStore = localStorage): void {
  const others = Object.entries(stored(store)).filter(([id]) => id !== workId)
  const kept = [...others, [workId, look] as const].slice(-MOST_BOARDS)
  try {
    store.setItem(STORAGE_KEY, JSON.stringify(Object.fromEntries(kept)))
  } catch {
    // Storage the machine refuses: the badge then lives as long as the board.
  }
}
