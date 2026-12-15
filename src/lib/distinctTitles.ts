/** What ends the first word of a title when it stands for the whole start. */
const TRAILING = /[\s,.:;!?·–—-]+$/u

/**
 * Titles cut to a narrow place keep what tells them apart (v0.204).
 *
 * Where two titles of one view begin alike - a song's clip, its audio and its
 * short, "Coffee with a friend (video)" and "Coffee with a friend (audio)" -
 * the shared start gives way to its first word and an ellipsis, and the
 * place reads "Coffee… (video)" and "Coffee… (audio)" rather than "Coffee
 * wit…" twice. The cut falls where a word begins, so the tail is words and
 * not the end of one. A title no other in the view shares a long start with
 * is left whole, and so is one the shortening would not shorten.
 *
 * `least` is the shortest shared start worth folding: "Part 1" and "Part 2"
 * are short enough to read whole.
 */
export function distinctTitles(titles: readonly string[], least = 8): Map<string, string> {
  const unique = [...new Set(titles)]
  const shown = new Map<string, string>()
  for (const title of unique) {
    let shared = 0
    for (const other of unique) {
      if (other !== title) shared = Math.max(shared, commonStart(title, other))
    }
    const cut = wordStartAtOrBefore(title, shared)
    const head = (title.split(/\s+/u)[0] ?? '').replace(TRAILING, '')
    const tail = title.slice(cut).trimStart()
    const folded = `${head}… ${tail}`
    const worth = cut >= least && head !== '' && tail !== '' && folded.length < title.length
    shown.set(title, worth ? folded : title)
  }
  return shown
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
