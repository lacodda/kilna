import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Mod+Z inside a field (v1.9.1): the field's own undo while it holds words
 * nobody saved, the workspace's the rest of the time - and by the place of the
 * key, so it is one key on every layout.
 */

let backend: Backend

beforeEach(() => {
  backend = mockBackend({
    ...answersFor(studio()),
    last_undoable: () => ({
      undoable: {
        operationId: 'op-1',
        action: 'undo.cut.update',
        params: {},
        also: 0,
        whole: false,
        at: '2020-01-01T00:00:00.000Z',
      },
      stoppedBy: null,
    }),
    undo_last: () => ({
      operationId: 'op-1',
      action: 'undo.cut.update',
      params: {},
      also: 0,
      whole: false,
      at: '2020-01-01T00:00:00.000Z',
    }),
  })
})

const start = async () => {
  const { client } = renderApp(`/works/${IDS.short}/cuts`)
  const [field] = await screen.findAllByRole('textbox', { name: en.scenes.startsAt })
  await settled(client)
  field!.focus()
  return field!
}
/** The key where Z is, on a Russian layout. */
const press = (field: HTMLElement, over = {}) =>
  fireEvent.keyDown(field, { key: 'я', code: 'KeyZ', ctrlKey: true, ...over })

describe('Mod+Z in a field', () => {
  it('takes back the last change when the field has nothing of its own', async () => {
    const field = await start()
    expect(press(field)).toBe(false)
    await waitFor(() => expect(backend.argsOf('undo_last')).toEqual([{ operation: 'op-1' }]))
  })

  it('is left to the field while its words are not saved', async () => {
    const field = await start()
    fireEvent.input(field, { target: { value: '0:14' } })
    expect(press(field)).toBe(true)
    expect(backend.argsOf('undo_last')).toEqual([])
  })

  it('does again what was taken back with Shift, and with Y', async () => {
    const gesture = {
      operationId: 'op-1',
      action: 'undo.cut.update',
      params: {},
      also: 0,
      whole: false,
      at: '2020-01-01T00:00:00.000Z',
    }
    backend.answer('last_undone', () => gesture)
    backend.answer('redo_last', () => gesture)
    const field = await start()
    expect(press(field, { shiftKey: true })).toBe(false)
    await waitFor(() => expect(backend.argsOf('redo_last')).toEqual([{ operation: 'op-1' }]))
    expect(await screen.findByText(/^Done again: /)).toBeInTheDocument()
    expect(press(field, { key: 'н', code: 'KeyY' })).toBe(false)
    await waitFor(() => expect(backend.argsOf('redo_last')).toHaveLength(2))
    expect(backend.argsOf('undo_last')).toEqual([])
  })
})
