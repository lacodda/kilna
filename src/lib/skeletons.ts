/** A line that names a part of a text: `[Chorus]`, `## The turn`. */
const MARK = /^[ \t]*(?:\[[^\]\n]+\]|#{1,6}[ \t]+\S.*)[ \t]*$/m

/**
 * Whether a text pasted over an untouched skeleton is the whole text, and so
 * takes the skeleton's place (v0.233).
 *
 * The skeleton is the form's, not the person's: a finished lyric pasted into
 * it used to land above an empty `[Intro]` … `[Outro]` that had to be
 * selected and deleted. A text of several lines that brings its own parts is
 * the whole of it wherever the caret stood. One without parts is too, unless
 * the caret was put inside the skeleton first - a verse pasted under
 * `[Verse 1]` goes where it was pointed. A word or a line is never the whole.
 */
export function replacesSkeleton(pasted: string, skeleton: string, caret: number): boolean {
  if (!pasted.trim().includes('\n')) return false
  if (MARK.test(pasted)) return true
  return skeleton.slice(0, caret).trim() === '' || skeleton.slice(caret).trim() === ''
}
