import { useEffect, useState, type RefObject } from 'react'

/**
 * The height a day of the month has for what stands on it, in pixels: every
 * day is the same height, so one is asked.
 *
 * `drawn` names what is on screen - another month has five weeks or six, and
 * its days another height, while the grid itself keeps its size. Nothing is
 * measured where nothing is laid out, and a day is then one line a release.
 */
export function useDayRoom(grid: RefObject<HTMLElement | null>, drawn: string): number {
  const [room, setRoom] = useState(0)
  useEffect(() => {
    const element = grid.current
    if (element === null || typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(() => {
      const lines = element.querySelector<HTMLElement>('[data-day-lines]')
      if (lines !== null) setRoom(lines.clientHeight)
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [grid, drawn])
  return room
}
