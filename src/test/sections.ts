import { act, fireEvent, screen, within } from '@testing-library/react'

/**
 * Open a section of a column that opens one at a time (v0.234), as a person
 * does: by the line it is shut to. One already open is left as it is.
 */
export async function openSection(title: string) {
  const section = await screen.findByRole('region', { name: title })
  const line = within(section).queryByRole('button', {
    name: (name) => name.startsWith(title),
    expanded: false,
  })
  if (line !== null) await act(async () => fireEvent.click(line))
  return screen.getByRole('region', { name: title })
}
