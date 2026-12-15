import { fireEvent } from '@testing-library/react'

/**
 * Type `text` into a field the way a person does: one input event that says
 * it was typed. Base UI's combobox tells typing from autofill by the event's
 * `inputType`, and lights its first match only for typing (`autoHighlight`) -
 * the row Enter takes. `fireEvent.change` sends an event with no
 * `inputType`, so a test that typed with it never saw that highlight, and
 * Enter in a palette was left to the live run (4595 p.5).
 */
export function typeInto(field: HTMLElement, text: string): void {
  fireEvent.input(field, { target: { value: text }, inputType: 'insertText', data: text })
}
