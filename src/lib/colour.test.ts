import { describe, expect, it } from 'vitest'
import { isPale } from '@/lib/colour'
import { SPACE_COLOURS } from '@/features/spaces/look'

describe('a colour a white mark stands on', () => {
  it('is dark enough in every one offered, and pale where a dark mark reads better', () => {
    for (const colour of SPACE_COLOURS) expect(isPale(colour), colour).toBe(false)
    expect(isPale('#FFE08A')).toBe(true)
    expect(isPale('#5EC486')).toBe(true)
    expect(isPale('nonsense')).toBe(false)
  })
})
