import { useCallback, useEffect, useState, type Dispatch, type SetStateAction } from 'react'
import { useLocation } from 'react-router'
import { isFresh, useEntryState } from '@/lib/trail'
import { fromSpace, keepInSpace } from '@/lib/spaceStore'

/**
 * A screen's state that lasts: `useEntryState` - so the way back finds what
 * the entry was left with - whose new entries start from the last value the
 * space kept rather than from `initial`, a restart of kilna included
 * (v0.245). A screen started afresh from the rail (v0.197) starts from
 * `initial`, and the space keeps that. `still` is for a value that grows
 * old: whether one kept on a given day is worth finding again.
 *
 * The calendar is the screen it was made for (v0.195). Left on January to
 * open a work, and come to again from the rail, it stood on December - the
 * history kept the entry's month (ADR 0114), but a new visit is a new entry,
 * and planning a month is done over many visits.
 */
export function useLastingState<T>(
  name: string,
  valid: (value: unknown) => value is T,
  initial: T | (() => T),
  still?: (value: T, keptOn: string) => boolean,
): [T, Dispatch<SetStateAction<T>>] {
  const { key } = useLocation()
  const [value, setValue] = useEntryState<T>(
    name,
    () =>
      (isFresh(key) ? undefined : fromSpace(name, valid, still)) ??
      (typeof initial === 'function' ? (initial as () => T)() : initial),
  )
  useEffect(() => keepInSpace(name, value), [name, value])
  return [value, setValue]
}

/**
 * A choice made inside a card that the next work of the same kind opens with
 * (v0.196): the lane of the Versions tab, the commentary beside it, reading
 * or editing, how the files are arranged. Kept for the space, per kind of
 * work - a song's text lane is not a video's - and `undefined` until one is
 * made, or while the kind is not known yet, so the caller's own default
 * stands. What an address asks for is the caller's to put first.
 */
export function useKindChoice<T>(
  name: string,
  kind: string | undefined,
  valid: (value: unknown) => value is T,
): [T | undefined, (value: T) => void] {
  const stored = kind === undefined ? undefined : `${name}.${kind}`
  const [held, setHeld] = useState(() => ({
    stored,
    value: stored === undefined ? undefined : fromSpace(stored, valid),
  }))
  // Another work of another kind in the same card: read its own.
  if (held.stored !== stored) {
    setHeld({ stored, value: stored === undefined ? undefined : fromSpace(stored, valid) })
  }
  const choose = useCallback(
    (value: T) => {
      if (stored === undefined) return
      keepInSpace(stored, value)
      setHeld({ stored, value })
    },
    [stored],
  )
  return [held.stored === stored ? held.value : undefined, choose]
}
