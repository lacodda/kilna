import { describe, expect, it } from 'vitest'
import { gistOf } from './gist'

describe('gistOf', () => {
  it('is the first line that says something, undressed', () => {
    expect(gistOf('### Changes\n\n- **Stage:** raw → ready\n- **Star:** none')).toBe(
      'Stage: raw → ready',
    )
    expect(gistOf('a line\nanother')).toBe('a line')
    expect(gistOf('\n\n')).toBe('')
  })

  it('says every field with what becomes of it', () => {
    const body =
      '**Goes out**\n\n2026-10-02 → 2026-10-09\n\n**Title**\n\n_cleared_\n\n' +
      '**Description**\n\nThe first line.\nThe second.'
    expect(gistOf(body)).toBe(
      'Goes out: 2026-10-02 → 2026-10-09 · Title: cleared · Description: The first line.',
    )
  })

  it('says a name nothing follows as it is', () => {
    expect(gistOf('**Title**\n\n**Tags**\n\nsea')).toBe('Title · Tags: sea')
  })
})
