import type { LineMark, Mark } from '@/components/ui/marked-text'

/**
 * A skill's method as its editor draws it (FR-17): markdown read by its marks,
 * and every name in backticks read for what it is - a tool of the MCP server
 * an agent reads or proposes through (`workspace`, `canon`, `brief`), a skill
 * of the profile (`critique`), or a word of code that is neither (a field, an
 * argument).
 *
 * Grounds and lines, never ink or weight: the marks are drawn on a mirror
 * under the field, whose letters are the textarea's, and a bold run would
 * widen the mirror's letters off the ones the caret is on.
 */

/** A tool of the server the method names. */
export const ENTITY_MARK = 'method-entity rounded-sm bg-accent-soft'
/** A skill of the profile the method names. */
export const SKILL_MARK =
  'method-skill rounded-sm underline decoration-accent decoration-dotted underline-offset-[0.2em]'
/** Any other word in backticks. */
export const CODE_MARK = 'method-code rounded-sm bg-soft'
/** `**strong**` - underlined, since it cannot be bolder. */
export const STRONG_MARK = 'underline decoration-line-2 underline-offset-[0.2em]'
/** A heading's whole line. */
export const HEADING_LINE = 'rounded-sm bg-softer'
/** A line inside a fenced block, its fences included. */
export const FENCED_LINE = 'bg-softer'

const HEADING = /^#{1,6}\s/
const FENCE = /^\s*(```|~~~)/
const CODE = /`([^`\n]+)`/g
const STRONG = /\*\*(?=\S)[^*\n]*\S\*\*/g

export interface MethodMarks {
  marks: Mark[]
  lineMarks: LineMark[]
}

export function methodMarks(
  text: string,
  entities: ReadonlySet<string>,
  skills: ReadonlySet<string>,
): MethodMarks {
  const marks: Mark[] = []
  const lineMarks: LineMark[] = []
  let offset = 0
  let fenced = false
  text.split('\n').forEach((line, index) => {
    const fence = FENCE.test(line)
    if (fenced || fence) lineMarks.push({ line: index, className: FENCED_LINE })
    else if (HEADING.test(line)) lineMarks.push({ line: index, className: HEADING_LINE })
    else marks.push(...spans(line, offset, entities, skills))
    if (fence) fenced = !fenced
    offset += line.length + 1
  })
  return { marks, lineMarks }
}

/** The marks of one line of prose, in order. A run of code inside a strong one
 *  is the code's: the strong run is cut where the code begins. */
function spans(
  line: string,
  offset: number,
  entities: ReadonlySet<string>,
  skills: ReadonlySet<string>,
): Mark[] {
  const code: Mark[] = [...line.matchAll(CODE)].map((match) => {
    const name = match[1]!.trim()
    return {
      start: offset + match.index,
      end: offset + match.index + match[0].length,
      className: entities.has(name) ? ENTITY_MARK : skills.has(name) ? SKILL_MARK : CODE_MARK,
    }
  })
  const strong: Mark[] = []
  for (const match of line.matchAll(STRONG)) {
    let start = offset + match.index
    const end = start + match[0].length
    for (const run of code) {
      if (run.end <= start || run.start >= end) continue
      if (run.start > start) strong.push({ start, end: run.start, className: STRONG_MARK })
      start = run.end
    }
    if (start < end) strong.push({ start, end, className: STRONG_MARK })
  }
  return [...code, ...strong].sort((a, b) => a.start - b.start)
}
