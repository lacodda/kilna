import { describe, expect, it } from 'vitest'
import { frameName } from '@/lib/videoFrame'

describe("a frame's name (v0.202)", () => {
  it('names the clip and the moment, in what a file name holds', () => {
    expect(frameName('take-2.mp4', 83)).toBe('take-2-frame-1-23.jpg')
    expect(frameName('take.final.mov', 4.54)).toBe('take.final-frame-0-04-5.jpg')
    expect(frameName('raw', 0)).toBe('raw-frame-0-00.jpg')
  })
})
