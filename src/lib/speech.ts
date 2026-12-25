/**
 * A text read aloud by a voice of the system (v1.38): what is said of it, and
 * by whom. The reading itself is `useReadAloud`.
 */

/** A line to say, and where it stands in the text. */
export interface SpokenLine {
  line: number
  text: string
}

/** The name of a part, a rule, the ruling of a table: drawn, not said. */
const SILENT = /^\s*(?:\[[^\]]*\]|[-*_=\s]{3,}|[|:\s-]+)\s*$/

/**
 * The lines of a text that are said, in order: not the names of its parts, not
 * a line with nothing in it to say. Markdown is read as its words, without the
 * marks that set them.
 */
export function spokenLines(text: string, markdown = false): SpokenLine[] {
  return text.split('\n').flatMap((written, line) => {
    if (SILENT.test(written)) return []
    const said = (markdown ? withoutMarks(written) : written).trim()
    return /[\p{L}\p{N}]/u.test(said) ? [{ line, text: said }] : []
  })
}

function withoutMarks(line: string): string {
  return line
    .replace(/^\s*(?:#{1,6}\s+|>\s?|[-*+]\s+)+/, '')
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g, '$1')
    .replace(/[*_`~]+/g, '')
    .replace(/\s*\|\s*/g, ', ')
    .replace(/^[,\s]+|[,\s]+$/g, '')
}

/** The language a text is written in, as far as a voice is chosen by it: most
 *  of its letters are Cyrillic, or they are not. */
export function languageOf(text: string, latin: string): string {
  const cyrillic = text.match(/\p{Script=Cyrillic}/gu)?.length ?? 0
  const letters = text.match(/\p{L}/gu)?.length ?? 0
  return cyrillic * 2 > letters ? 'ru' : latin
}

/**
 * The voices that can read a language on this computer. Only those installed on
 * it: a voice of a service would send the text to that service, and a draft
 * does not leave the machine because someone wanted to hear it.
 */
export function voicesFor<V extends Pick<SpeechSynthesisVoice, 'lang' | 'localService'>>(
  voices: readonly V[],
  language: string,
): V[] {
  return voices.filter(
    (voice) => voice.localService && voice.lang.toLowerCase().startsWith(language.toLowerCase()),
  )
}
