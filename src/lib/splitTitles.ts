/** A title in two parts, which together are the whole of it. */
export interface SplitTitle {
  /** What gives way first when there is no room. */
  head: string
  /** What tells it apart from the titles it begins like: the end, kept. Empty
   *  when there is no such title. */
  tail: string
}

/**
 * Titles that begin alike, parted where they stop being alike (v0.237).
 *
 * A song's clip, its audio and its shorts are "Coffee with a friend (video)",
 * "Coffee with a friend (audio)", "Coffee with a friend (short 2)": cut at the
 * end to a narrow chip they are one title three times. Until v0.237 the start
 * was folded to its first word here, by counting letters - "Coffee… 2)" stood
 * in chips with room for the whole title. Now the parts are drawn whole and the
 * place they stand in shortens the first of them by what it has not got
 * (`TitleSplit`).
 *
 * The cut falls where a word begins, and a bracket is not cut into: what tells
 * "(short 2)" from "(short 3)" is the bracket, not "2)".
 */
export function splitTitles(titles: readonly string[]): Map<string, SplitTitle> {
  const unique = [...new Set(titles)]
  const parted = new Map<string, SplitTitle>()
  for (const title of unique) {
    let shared = 0
    for (const other of unique) {
      if (other !== title) shared = Math.max(shared, commonStart(title, other))
    }
    const at = bracketAround(title, wordStartAtOrBefore(title, shared))
    const head = title.slice(0, at).trimEnd()
    const tail = title.slice(head.length)
    parted.set(
      title,
      head === '' || tail.trim() === '' ? { head: title, tail: '' } : { head, tail },
    )
  }
  return parted
}

/** How many characters two titles begin with alike, ignoring case. */
function commonStart(one: string, other: string): number {
  const a = one.toLocaleLowerCase()
  const b = other.toLocaleLowerCase()
  let at = 0
  while (at < a.length && at < b.length && a[at] === b[at]) at += 1
  return at
}

/** The start of the word the character at `at` is in, or `at` itself when it
 *  stands between words. Zero when the first word runs past it. */
function wordStartAtOrBefore(title: string, at: number): number {
  if (at >= title.length) return title.length
  if (/\s/u.test(title[at] ?? '')) return at
  let start = at
  while (start > 0 && !/\s/u.test(title[start - 1] ?? '')) start -= 1
  return start
}

/** Where the bracket open at `at` began, or `at` when none is. */
function bracketAround(title: string, at: number): number {
  const before = title.slice(0, at)
  const opened = Math.max(before.lastIndexOf('('), before.lastIndexOf('['))
  const closed = Math.max(before.lastIndexOf(')'), before.lastIndexOf(']'))
  return opened > closed ? opened : at
}
