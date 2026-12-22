import { describe, expect, it } from 'vitest'
import { stepIn } from '@/lib/gridKeys'

// Three cards to a row, the last row short.
const places = [0, 1, 2, 3, 4, 5, 6, 7].map((n) => ({
  left: (n % 3) * 100,
  top: Math.floor(n / 3) * 80,
}))

describe('the arrows over a grid', () => {
  it('walk along it, across the end of a row, and stop at its ends', () => {
    expect(stepIn(places, 2, 'ArrowRight')).toBe(3)
    expect(stepIn(places, 3, 'ArrowLeft')).toBe(2)
    expect(stepIn(places, 0, 'ArrowLeft')).toBe(0)
    expect(stepIn(places, 7, 'ArrowRight')).toBe(7)
    expect(stepIn(places, 4, 'Home')).toBe(0)
    expect(stepIn(places, 4, 'End')).toBe(7)
  })

  it('go to the card above and below, the nearest where the row is short', () => {
    expect(stepIn(places, 1, 'ArrowDown')).toBe(4)
    expect(stepIn(places, 4, 'ArrowUp')).toBe(1)
    expect(stepIn(places, 5, 'ArrowDown')).toBe(7)
    // Nothing that way: the card stays.
    expect(stepIn(places, 1, 'ArrowUp')).toBe(1)
    expect(stepIn(places, 6, 'ArrowDown')).toBe(6)
  })

  it('leave every other key alone', () => {
    expect(stepIn(places, 1, 'a')).toBeUndefined()
  })
})
