/** Whether a text is a colour as a profile keeps one: `#RRGGBB`. */
export function isColour(text: string): boolean {
  return /^#[0-9a-fA-F]{6}$/.test(text)
}

/**
 * Whether a dark mark reads better than a white one on a colour: which of
 * the two stands further from it, by the contrast WCAG counts. A profile may
 * name any colour, and a white glyph on a pale one is not seen.
 */
export function isPale(hex: string): boolean {
  if (!isColour(hex)) return false
  const [red, green, blue] = [1, 3, 5].map((at) => {
    const part = parseInt(hex.slice(at, at + 2), 16) / 255
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  const light = 0.2126 * red + 0.7152 * green + 0.0722 * blue
  return (light + 0.05) ** 2 > 1.05 * 0.05
}

/** What the system's colour picker is shown while the text is not a colour
 *  yet: it takes nothing else. */
export function pickerValue(text: string): string {
  return isColour(text) ? text : '#000000'
}
