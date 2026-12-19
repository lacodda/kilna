import { describe, expect, it } from 'vitest'
import { replacesSkeleton } from '@/lib/skeletons'

const LYRIC = '[Intro]\n\n[Verse 1]\n\n[Chorus]\n\n[Outro]\n'
const WORDS = 'The tide goes out\nand takes the lamps'

describe('a text pasted over a skeleton', () => {
  it('takes its place when it brings its own parts, wherever the caret stood', () => {
    const whole = `[Verse 1]\n${WORDS}\n\n[Chorus]\nHold on`
    expect(replacesSkeleton(whole, LYRIC, 0)).toBe(true)
    expect(replacesSkeleton(whole, LYRIC, LYRIC.indexOf('[Chorus]'))).toBe(true)
    expect(replacesSkeleton('# One\n\nIt rained.', '# Plan\n\n# End', 8)).toBe(true)
  })

  it('takes its place without parts when the caret was not put inside', () => {
    expect(replacesSkeleton(WORDS, LYRIC, 0)).toBe(true)
    expect(replacesSkeleton(WORDS, LYRIC, LYRIC.length)).toBe(true)
  })

  it('goes where it was pointed, under a part', () => {
    expect(replacesSkeleton(WORDS, LYRIC, LYRIC.indexOf('[Chorus]') - 1)).toBe(false)
  })

  it('is never a word or a line', () => {
    expect(replacesSkeleton('harbour', LYRIC, 0)).toBe(false)
    expect(replacesSkeleton('[Bridge]\n', LYRIC, 0)).toBe(false)
  })
})
