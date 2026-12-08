import { useEffect, useState } from 'react'

/**
 * The time now, read again every `every` milliseconds: for what is said
 * about time passing - how long the rest of a batch will take - while
 * nothing else moves on the screen.
 */
export function useNow(every: number): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const tick = setInterval(() => setNow(Date.now()), every)
    return () => clearInterval(tick)
  }, [every])
  return now
}
