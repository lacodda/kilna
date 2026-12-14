import { useCallback, useEffect, useState, type Dispatch, type SetStateAction } from 'react'
import { useLocation } from 'react-router'
import { isFresh, useEntryState } from '@/lib/trail'
import { fromSession, keepForSession } from '@/lib/sessionStore'

/**
 * A screen's state that lasts the session: `useEntryState` - so the way back
 * finds what the entry was left with - whose new entries start from the last
 * value the session kept rather than from `initial`. A screen started afresh
 * from the rail (v0.197) starts from `initial`, and the session keeps that.
 */
export function useLastingState<T>(
  name: string,
  valid: (value: unknown) => value is T,
  initial: T | (() => T),
): [T, Dispatch<SetStateAction<T>>] {
  const { key } = useLocation()
  const [value, setValue] = useEntryState<T>(
    name,
    () =>
      (isFresh(key) ? undefined : fromSession(name, valid)) ??
      (typeof initial === 'function' ? (initial as () => T)() : initial),
  )
  useEffect(() => keepForSession(name, value), [name, value])
  return [value, setValue]
}

/**
 * A choice made inside a card that the next work of the same kind opens with
 * (v0.196): the lane of the Versions tab, the commentary beside it, reading
 * or editing, how the files are arranged. Kept for the session, per kind of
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
    value: stored === undefined ? undefined : fromSession(stored, valid),
  }))
  // Another work of another kind in the same card: read its own.
  if (held.stored !== stored) {
    setHeld({ stored, value: stored === undefined ? undefined : fromSession(stored, valid) })
  }
  const choose = useCallback(
    (value: T) => {
      if (stored === undefined) return
      keepForSession(stored, value)
      setHeld({ stored, value })
    },
    [stored],
  )
  return [held.stored === stored ? held.value : undefined, choose]
}
