import { describe, expect, it } from 'vitest'
import {
  CODE_MARK,
  ENTITY_MARK,
  FENCED_LINE,
  HEADING_LINE,
  methodMarks,
  SKILL_MARK,
  STRONG_MARK,
} from '@/lib/methodMarks'

const entities = new Set(['workspace', 'canon', 'propose_canon'])
const skills = new Set(['critique'])

/** Each mark as the words it covers, with its class. */
function read(text: string) {
  const { marks, lineMarks } = methodMarks(text, entities, skills)
  return {
    marks: marks.map((mark) => [text.slice(mark.start, mark.end), mark.className]),
    lines: lineMarks.map((mark) => [mark.line, mark.className]),
  }
}

describe('a method as its editor marks it', () => {
  it('tells a tool of the server from a skill of the profile and from any other code', () => {
    expect(read('Read `workspace`, then `critique`; page with `limit`.').marks).toEqual([
      ['`workspace`', ENTITY_MARK],
      ['`critique`', SKILL_MARK],
      ['`limit`', CODE_MARK],
    ])
  })

  it('counts its offsets across lines', () => {
    const text = 'One line.\nThen `canon`.'
    const { marks } = methodMarks(text, entities, skills)
    expect(text.slice(marks[0]!.start, marks[0]!.end)).toBe('`canon`')
  })

  it('marks a heading and a fenced block by their lines, and reads no names inside a fence', () => {
    const text = '# Role\n\n```\n`canon`\n```\nAfter `canon`.'
    expect(read(text)).toEqual({
      marks: [['`canon`', ENTITY_MARK]],
      lines: [
        [0, HEADING_LINE],
        [2, FENCED_LINE],
        [3, FENCED_LINE],
        [4, FENCED_LINE],
      ],
    })
  })

  it('cuts a strong run where code inside it begins, so no letter is marked twice', () => {
    expect(read('**Read `canon` first** and go.').marks).toEqual([
      ['**Read ', STRONG_MARK],
      ['`canon`', ENTITY_MARK],
      [' first**', STRONG_MARK],
    ])
  })
})
