import { beforeEach, describe, expect, it } from 'vitest'
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { announceEdited } from '@/lib/edited'
import { say, toastManager } from '@/lib/toast'
import type { Undoable } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderHookWithin } from '@/test/render'
import en from '@/i18n/locales/en.json'

/*
 * Every write offers itself back (v1.9.1): nobody has to remember to, one line
 * stands for any number of edits, and what changed nothing says nothing.
 */

let backend: Backend
let last: Undoable | null

/** The log after a write: its newest gesture, made now. */
const wrote = (id: string, action = 'undo.cut.update', at = new Date().toISOString()) => {
  last = { operationId: id, action, params: { name: '' }, also: 0, whole: false, at }
}

beforeEach(() => {
  last = null
  backend = mockBackend({
    last_undoable: () => ({ undoable: last, stoppedBy: null }),
    undo_last: ({ operation }) => ({ ...last!, operationId: operation as string }),
  })
  return () => {
    toastManager.close()
  }
})

const run = async (options: {
  mutationFn: () => Promise<unknown>
  onSuccess?: () => void
}): Promise<() => Promise<unknown>> => {
  const { result } = renderHookWithin(() => useAppMutation({ ...options }))
  await waitFor(() => expect(result.current).not.toBeNull())
  return () => act(() => result.current.mutateAsync())
}

const buttons = () => screen.queryAllByRole('button', { name: en.toast.undo })

describe('a write', () => {
  it('offers itself back in the words of the log, and goes back on the click', async () => {
    const write = await run({ mutationFn: async () => wrote('op-1') })
    await write()

    expect(await screen.findByText('Done: an edit to a stretch')).toBeInTheDocument()
    fireEvent.click(buttons()[0]!)
    await screen.findByText('Taken back: an edit to a stretch')
    expect(backend.argsOf('undo_last')).toEqual([{ operation: 'op-1' }])
    await waitFor(() => expect(buttons()).toHaveLength(0))
  })

  it('keeps one line for many edits, offering the last', async () => {
    let made = 0
    const write = await run({ mutationFn: async () => wrote(`op-${String((made += 1))}`) })
    await write()
    await screen.findByText('Done: an edit to a stretch')
    await write()
    await write()

    expect(buttons()).toHaveLength(1)
    await waitFor(() => expect(backend.argsOf('last_undoable')).toHaveLength(3))
    fireEvent.click(buttons()[0]!)
    await waitFor(() => expect(backend.argsOf('undo_last')).toEqual([{ operation: 'op-3' }]))
  })

  it('says nothing when it recorded nothing, whatever was done before it', async () => {
    wrote('op-old', 'undo.work.update', '2020-01-01T00:00:00.000Z')
    const write = await run({ mutationFn: async () => 'started' })
    await write()

    await waitFor(() => expect(backend.argsOf('last_undoable')).toHaveLength(1))
    expect(buttons()).toHaveLength(0)
  })

  it("puts the button on the screen's own words when it has some", async () => {
    const write = await run({
      mutationFn: async () => wrote('op-1'),
      onSuccess: () => say.ok('The stretch is moved'),
    })
    await write()

    await waitFor(() => expect(buttons()).toHaveLength(1))
    expect(screen.getByText('The stretch is moved')).toBeInTheDocument()
    expect(screen.queryByText('Done: an edit to a stretch')).toBeNull()
  })

  it('is offered once when the screen offers it itself', async () => {
    const { result } = renderHookWithin(() =>
      useAppMutation({
        mutationFn: async () => wrote('op-1'),
        onSuccess: () =>
          announceEdited({ client: client(), message: 'Moved by hand', refresh: [] }),
      }),
    )
    const { client: held } = renderHookWithin(() => null)
    const client = () => held
    await waitFor(() => expect(result.current).not.toBeNull())
    await act(() => result.current.mutateAsync())

    await screen.findAllByText('Moved by hand')
    await waitFor(() => expect(backend.argsOf('last_undoable')).toHaveLength(2))
    expect(screen.queryByText('Done: an edit to a stretch')).toBeNull()
  })
})
