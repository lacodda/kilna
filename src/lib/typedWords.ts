/**
 * The words typed into a Combobox whose text is the value itself - a topic, a
 * channel, a field's name - with the list under it only offering some.
 *
 * Base UI takes the text for a filter: once the list has closed it puts the
 * box back to the item that was picked, and to nothing when none was. So a
 * topic nobody had used yet was wiped a moment after its last suggestion
 * stopped matching. What is taken here is what a person typed; a pick is
 * said by `onValueChange`.
 */
export const typedWords =
  (set: (text: string) => void) =>
  (text: string, details: { reason: string }): void => {
    if (details.reason === 'input-change') set(text)
  }
