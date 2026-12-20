import { describe, expect, it } from 'vitest'
import { clipped, ring, toneOf } from './graph'

// v0.143, FR-18 18.4: what the two drawings of the canon share.
describe('the graph of the canon', () => {
  it('puts the cards around one on a ring, the first at the top', () => {
    const [first, second] = ring(4, 10, { x: 50, y: 50 })
    expect(first!.x).toBeCloseTo(50)
    expect(first!.y).toBeCloseTo(40)
    expect(second!.x).toBeCloseTo(60)
    expect(second!.y).toBeCloseTo(50)
  })

  it('cuts a long label and colours a kind by its place in the profile', () => {
    expect(clipped('Neighbour and first listener', 14)).toBe('Neighbour and…')
    expect(clipped('Sister')).toBe('Sister')
    expect(toneOf('location', ['character', 'location'])).toContain('info')
    expect(toneOf('nonesuch', ['character'])).toContain('fill-soft')
  })
})
