import { beforeEach, expect, it } from 'vitest'
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import { toastManager } from '@/lib/toast'
import { mockBackend, type Backend } from '@/test/backend'
import { renderHookWithin } from '@/test/render'
import en from '@/i18n/locales/en.json'
import { useDismissProposal } from './useDismissProposal'

/*
 * A proposal turned down by a slip waits again (v1.9.2). The log holds nothing
 * of it, so the button is its only way back.
 */

let backend: Backend

beforeEach(() => {
  backend = mockBackend({
    last_undoable: () => ({ undoable: null, stoppedBy: null }),
    dismiss_proposal: () => null,
    restore_proposal: () => null,
  })
  return () => {
    toastManager.close()
  }
})

it('a proposal turned down is taken back from its own line', async () => {
  const { result } = renderHookWithin(() => useDismissProposal([]))
  await waitFor(() => expect(result.current).not.toBeNull())
  await act(() => result.current.mutateAsync('m-1'))

  fireEvent.click(await screen.findByRole('button', { name: en.toast.undo }))
  await screen.findByText(en.undo.back)
  expect(backend.argsOf('restore_proposal')).toEqual([{ messageId: 'm-1' }])
  expect(backend.argsOf('undo_last')).toEqual([])
})
