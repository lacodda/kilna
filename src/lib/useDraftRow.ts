import { useCallback, useEffect, useRef } from 'react'

/** The address a row not made yet is open at: `/notes/new`, `/styles/new`. */
export const NEW = 'new'

interface Options<T extends { id: string }, P> {
  /** The row open, or '' for one that is not in the database yet. */
  id: string
  /** Make it, with the first thing written in it. */
  create: (change: P) => Promise<T>
  update: (id: string, change: P) => Promise<T>
  /** It exists now, and the editor is still open on it. */
  onMade?: (row: T) => void
}

/**
 * A row that enters the database with the first thing written in it (v0.233).
 *
 * "New note" and "New style" used to make the row and then open it, so every
 * look at an empty editor left an "Empty note" in the list. The editor opens
 * on nothing instead, and the first write makes the row: one made and one
 * changed are the same call for whoever writes. A write that arrives while
 * the row is being made waits for it, so two keystrokes never make two rows.
 */
export function useDraftRow<T extends { id: string }, P>({
  id,
  create,
  update,
  onMade,
}: Options<T, P>) {
  // Refs: a write started on one render outlives it, and has to see the row
  // made meanwhile rather than the one its own render knew.
  const row = useRef<string | null>(id === '' ? null : id)
  const making = useRef<Promise<T> | null>(null)
  const open = useRef(true)
  const calls = useRef({ create, update, onMade })
  useEffect(() => {
    calls.current = { create, update, onMade }
  })
  useEffect(() => {
    open.current = true
    return () => {
      open.current = false
    }
  }, [])

  const make = useCallback((change: P): Promise<T> => {
    const made = calls.current.create(change).then(
      (created) => {
        row.current = created.id
        // Left before it was made: the words are kept, the person stays
        // where they went.
        if (open.current) calls.current.onMade?.(created)
        return created
      },
      (cause: unknown) => {
        // The next write tries again.
        making.current = null
        throw cause
      },
    )
    making.current = made
    return made
  }, [])

  /** Write a change: into the row, or into a row made for it. */
  const write = useCallback(
    async (change: P): Promise<T> => {
      const wait = making.current
      if (row.current === null && wait === null) return make(change)
      const to = row.current ?? (await wait)?.id
      // Waiting for one that could not be made: this write makes it.
      return to === undefined ? make(change) : calls.current.update(to, change)
    },
    [make],
  )

  /** The row's id, making the row first when there is none: for what hangs
   *  on a row rather than being written in it - a picture, a work. */
  const ensure = useCallback(
    async (change: P): Promise<string> =>
      row.current ?? (await (making.current ?? make(change))).id,
    [make],
  )

  /** Whether the row exists, or is being made. */
  const exists = useCallback(() => row.current !== null || making.current !== null, [])

  return { write, ensure, exists }
}
