/**
 * What a comparison of two versions says to take, read out of its prose
 * (v1.38).
 *
 * The method asks for two things a machine can follow: passages quoted under a
 * heading that names one of the two versions, and a table of which part to take
 * from which. Both are read by the versions' numbers, not by the words around
 * them, so a review in any language is read the same way. What is said of both
 * versions, or of neither, is left for the person to pick.
 */
import type { MergeRow, Side } from '@/lib/merge'
import { sectionLines } from '@/lib/sections'

type One = 'a' | 'b'
type Names = Readonly<Record<One, string>>

const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/** Which of the two is named here, when exactly one is: `v5`, never in `v50`. */
function namedIn(text: string, names: Names): One | null {
  const says = (name: string) =>
    new RegExp(`(?<![\\p{L}\\p{N}])${escaped(name)}(?![\\p{L}\\p{N}])`, 'iu').test(text)
  const [a, b] = [says(names.a), says(names.b)]
  return a === b ? null : a ? 'a' : 'b'
}

/** A line by its words: a review drops a comma or a stress mark in quoting. */
const plain = (line: string) =>
  line
    .normalize('NFD')
    .replace(/\u0301/g, '')
    .normalize('NFC')
    .toLowerCase()
    .replace(/ё/g, 'е')
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()

export function advised(
  rows: readonly MergeRow[],
  review: string,
  names: Names,
): Map<number, Side> {
  const quoted: Record<One, Set<string>> = { a: new Set(), b: new Set() }
  const parts = new Map<string, One>()
  let under: One | null = null
  for (const line of review.split('\n')) {
    const heading = /^\s*#{1,6}\s+(.*)$/.exec(line)
    const quote = /^\s*(?:>\s?)+(.*)$/.exec(line)
    if (heading !== null) under = namedIn(heading[1]!, names)
    else if (quote !== null && under !== null) {
      // The number before the line is a label, and a slash a line break.
      const said = quote[1]!.replace(new RegExp(`^\\W*${escaped(names[under])}\\W+`, 'iu'), '')
      for (const piece of [said, ...said.split(' / ')]) {
        if (plain(piece) !== '') quoted[under].add(plain(piece))
      }
    } else if (/^\s*\|/.test(line)) {
      const [part, from] = line.split('|').slice(1)
      const side = from === undefined ? null : namedIn(from, names)
      if (side !== null && part !== undefined && plain(part) !== '') parts.set(plain(part), side)
    }
  }

  const sides = new Map<number, Side>()
  const part: Record<One, string> = { a: '', b: '' }
  const readPart = (lines: readonly string[], side: One) => {
    const last = sectionLines(lines.join('\n')).at(-1)
    if (last !== undefined) part[side] = plain(lines[last]!)
  }
  rows.forEach((row, index) => {
    if (row.kind === 'same') {
      readPart(row.lines, 'a')
      readPart(row.lines, 'b')
      return
    }
    readPart(row.a, 'a')
    readPart(row.b, 'b')
    const has = (side: One) => row[side].some((line) => quoted[side].has(plain(line)))
    const [a, b] = [has('a'), has('b')]
    // A line quoted decides for itself; the table, for what is left of a part.
    const side = a === b ? (parts.get(part.a) ?? parts.get(part.b)) : a ? 'a' : 'b'
    if (side !== undefined) sides.set(index, side)
  })
  return sides
}
