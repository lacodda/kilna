/** A line that is nothing but a name in bold: what the next one is of. */
const NAME = /^\*\*([^*]+)\*\*$/

/**
 * What a proposal says, at a glance, from the body it was written out with:
 * the first line with words in it, the marks of the text left out, since a
 * heading only names a part. A body that goes field by field says each with
 * its name - "Title: cleared · Tags: sea, night" - because a name alone says
 * that something changes and not what becomes of it.
 */
export function gistOf(body: string): string {
  const lines = body
    .split('\n')
    .map((one) => one.trim())
    .filter((one) => one !== '' && !one.startsWith('#'))
  const first = lines[0] ?? ''
  if (!NAME.test(first)) return plain(first)
  const said: string[] = []
  lines.forEach((line, index) => {
    const name = NAME.exec(line)?.[1]
    const value = lines[index + 1]
    if (name === undefined) return
    said.push(value === undefined || NAME.test(value) ? name : `${name}: ${plain(value)}`)
  })
  return said.join(' · ')
}

/** A line without the marks it is dressed with. */
function plain(line: string): string {
  return line
    .replace(/^[-*]\s+/, '')
    .replaceAll('**', '')
    .replace(/^_(.*)_$/, '$1')
}
