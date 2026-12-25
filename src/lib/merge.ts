/**
 * One text put together from two versions, a line at a time (v1.38).
 *
 * The rows are the comparison of `lib/diff` read for choosing: what the two
 * share is there once, and where they part each line stands beside the one it
 * replaced. Whatever is chosen, nothing is written here - a line comes from
 * one version or the other, word for word.
 */
import { diffLines } from '@/lib/diff'

export type MergeRow =
  | { kind: 'same'; lines: readonly string[] }
  | {
      kind: 'differ'
      /** The run of changes it belongs to, for taking a whole one at once. */
      run: number
      /** What the first version has here; empty where it has nothing. */
      a: readonly string[]
      b: readonly string[]
    }

/** The first version's line, the second's, or one after the other. */
export type Side = 'a' | 'b' | 'both'

/** Above this many pairs a run is matched by place, not by likeness. */
const PAIRS_LIMIT = 40_000

export function mergeRows(a: string, b: string): MergeRow[] {
  const rows: MergeRow[] = []
  let gone: string[] = []
  let come: string[] = []
  let run = 0
  const close = () => {
    if (gone.length === 0 && come.length === 0) return
    for (const pair of paired(gone, come)) rows.push({ kind: 'differ', run, ...pair })
    run += 1
    gone = []
    come = []
  }
  for (const change of diffLines(a, b)) {
    if (change.kind === 'removed') gone.push(change.text)
    else if (change.kind === 'added') come.push(change.text)
    else {
      close()
      rows.push({ kind: 'same', lines: [change.text] })
    }
  }
  close()
  return rows
}

/**
 * The text the choices make: `sides` holds one by the row's index, and a row
 * nobody chose for reads as the first version.
 */
export function assembled(rows: readonly MergeRow[], sides: ReadonlyMap<number, Side>): string {
  return rows.flatMap((row, index) => taken(row, sides.get(index))).join('\n')
}

/** The lines a row comes to, given what was chosen for it. */
export function taken(row: MergeRow, side: Side = 'a'): readonly string[] {
  if (row.kind === 'same') return row.lines
  return side === 'both' ? together(row.a, row.b) : row[side]
}

/** Both lines, and the blank ones that followed either after the two. */
function together(a: readonly string[], b: readonly string[]): string[] {
  const filled = (lines: readonly string[]) => lines.filter((line) => line.trim() !== '')
  const blank = (lines: readonly string[]) => lines.filter((line) => line.trim() === '')
  const [ofA, ofB] = [blank(a), blank(b)]
  return [...filled(a), ...filled(b), ...(ofA.length >= ofB.length ? ofA : ofB)]
}

interface Pair {
  a: readonly string[]
  b: readonly string[]
}

/**
 * The lines of a run, each beside the one it most likely replaced, in order.
 *
 * As many are paired as can be, the likest first: a line rewritten from
 * scratch still stands beside what it was rewritten from. The name of a part
 * is only ever beside another name.
 */
function paired(gone: readonly string[], come: readonly string[]): Pair[] {
  const a = withBlanks(gone)
  const b = withBlanks(come)
  const near = a.length * b.length <= PAIRS_LIMIT
  const words = { a: a.map(wordsOf), b: b.map(wordsOf) }
  const worth = (i: number, j: number): number => {
    if (isName(a[i]!) !== isName(b[j]!)) return Number.NEGATIVE_INFINITY
    return 0.1 + (near ? alike(words.a[i]!, words.b[j]!) : 0)
  }

  if (!near) {
    return Array.from({ length: Math.max(a.length, b.length) }, (_, at) => ({
      a: a[at] ?? [],
      b: b[at] ?? [],
    }))
  }

  // best[i][j] - the most a[i..] and b[j..] can be worth together.
  const best: number[][] = Array.from({ length: a.length + 1 }, () =>
    new Array<number>(b.length + 1).fill(0),
  )
  for (let i = a.length - 1; i >= 0; i -= 1) {
    for (let j = b.length - 1; j >= 0; j -= 1) {
      best[i]![j] = Math.max(worth(i, j) + best[i + 1]![j + 1]!, best[i + 1]![j]!, best[i]![j + 1]!)
    }
  }
  const pairs: Pair[] = []
  let i = 0
  let j = 0
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && best[i]![j] === worth(i, j) + best[i + 1]![j + 1]!) {
      pairs.push({ a: a[i]!, b: b[j]! })
      i += 1
      j += 1
    } else if (j >= b.length || (i < a.length && best[i]![j] === best[i + 1]![j]!)) {
      pairs.push({ a: a[i]!, b: [] })
      i += 1
    } else {
      pairs.push({ a: [], b: b[j]! })
      j += 1
    }
  }
  return pairs
}

/**
 * Lines with the blank ones after each: a blank line is no choice of its own,
 * it goes with the line it closes. Those at the head go with the first.
 */
function withBlanks(lines: readonly string[]): string[][] {
  const groups: string[][] = []
  let begun = false
  for (const line of lines) {
    const blank = line.trim() === ''
    const last = groups.at(-1)
    if (last === undefined || (!blank && begun)) groups.push([line])
    else last.push(line)
    begun ||= !blank
  }
  return groups
}

function isName(lines: readonly string[]): boolean {
  return lines.some((line) => /^\s*\[.*\]\s*$/.test(line))
}

function wordsOf(lines: readonly string[]): string[] {
  return (
    lines
      .join(' ')
      .toLowerCase()
      .match(/[\p{L}\p{N}]+/gu) ?? []
  )
}

/** How much of the longer of two lines the other has, word by word: 0 to 1. */
function alike(a: readonly string[], b: readonly string[]): number {
  if (a.length === 0 || b.length === 0) return 0
  const rest = [...b]
  let shared = 0
  for (const word of a) {
    const at = rest.indexOf(word)
    if (at === -1) continue
    rest.splice(at, 1)
    shared += 1
  }
  return shared / Math.max(a.length, b.length)
}
