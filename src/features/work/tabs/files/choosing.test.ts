import { describe, expect, it } from 'vitest'
import { between, stepFrom, touches, type Box } from './choosing'

/** Tiles three to a row, 100 wide and 80 high with 10 between; `count`
 *  files in all. */
function grid(count: number): Box[] {
  return Array.from({ length: count }, (_, at) => {
    const [row, column] = [Math.floor(at / 3), at % 3]
    return { left: column * 110, right: column * 110 + 100, top: row * 90, bottom: row * 90 + 80 }
  })
}

describe('walking the files by the keyboard (v0.263)', () => {
  it('walks a list up and down, and goes nowhere across', () => {
    const rows = grid(3).map((_, at) => ({
      left: 0,
      right: 400,
      top: at * 30,
      bottom: at * 30 + 28,
    }))
    expect(stepFrom(rows, 1, 'ArrowDown', false)).toBe(2)
    expect(stepFrom(rows, 1, 'ArrowUp', false)).toBe(0)
    expect(stepFrom(rows, 2, 'ArrowDown', false)).toBeUndefined()
    expect(stepFrom(rows, 1, 'ArrowRight', false)).toBeUndefined()
    expect(stepFrom(rows, 1, 'End', false)).toBe(2)
    expect(stepFrom(rows, 1, 'Home', false)).toBe(0)
  })

  it('walks a grid by its rows and columns', () => {
    const tiles = grid(8)
    expect(stepFrom(tiles, 1, 'ArrowDown', true)).toBe(4)
    expect(stepFrom(tiles, 4, 'ArrowUp', true)).toBe(1)
    expect(stepFrom(tiles, 2, 'ArrowRight', true)).toBe(3)
    expect(stepFrom(tiles, 3, 'ArrowLeft', true)).toBe(2)
    // The short last row is reached from the column above its end.
    expect(stepFrom(tiles, 5, 'ArrowDown', true)).toBe(7)
    expect(stepFrom(tiles, 7, 'ArrowDown', true)).toBeUndefined()
    expect(stepFrom(tiles, 0, 'ArrowUp', true)).toBeUndefined()
  })

  it('steps over a group heading between two rows', () => {
    // Two groups: the second starts lower, past its heading.
    const tiles = [...grid(2), { left: 0, right: 100, top: 140, bottom: 220 }]
    expect(stepFrom(tiles, 1, 'ArrowDown', true)).toBe(2)
    expect(stepFrom(tiles, 2, 'ArrowUp', true)).toBe(0)
  })

  it('has nowhere to go among no files', () => {
    expect(stepFrom([], 0, 'Home', true)).toBeUndefined()
  })
})

describe('a band over the files (v0.263)', () => {
  it('is the box between its corners, drawn either way', () => {
    expect(between({ x: 50, y: 70 }, { x: 10, y: 20 })).toEqual({
      left: 10,
      top: 20,
      right: 50,
      bottom: 70,
    })
  })

  it('takes a file it touches, and none it only borders', () => {
    const tile = { left: 100, top: 100, right: 200, bottom: 200 }
    expect(touches({ left: 190, top: 190, right: 300, bottom: 300 }, tile)).toBe(true)
    expect(touches({ left: 200, top: 0, right: 300, bottom: 300 }, tile)).toBe(false)
  })
})

describe('the bar of the files chosen (v0.263)', () => {
  it('stands every gesture that fits, and the rest under More', async () => {
    const { fitting } = await import('./FileSelection')
    // Three gestures of 100 with the gap of 8 between: 324 in all.
    expect(fitting([100, 100, 100], 324, 60)).toBe(3)
    // Short of that, More takes 68 of the room first.
    expect(fitting([100, 100, 100], 300, 60)).toBe(2)
    expect(fitting([100, 100, 100], 120, 60)).toBe(0)
  })
})
