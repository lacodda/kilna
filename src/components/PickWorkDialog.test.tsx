import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import { createQueryClient } from '@/lib/query/client'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend } from '@/test/backend'
import { typeInto } from '@/test/typing'
import { answersFor, studio } from '@/test/workspace'
import { PickWorkDialog } from './PickWorkDialog'

/*
 * Picking a work by its name (v0.95, the live run's find): the first match
 * stands lit as the name is typed, so Enter takes it rather than closing the
 * dialog with nothing picked. Once only the live run held this (4595 p.5).
 */

beforeEach(() => {
  mockBackend(answersFor(studio()))
})

function open() {
  const onPick = vi.fn()
  const onOpenChange = vi.fn()
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext value={studio().profile}>
        <PickWorkDialog open onOpenChange={onOpenChange} onPick={onPick} title="Pick a work" />
      </ProfileContext>
    </Providers>,
  )
  return { onPick, onOpenChange }
}

describe('picking a work by its name', () => {
  it('takes the first match when Enter is pressed after typing', async () => {
    const { onPick, onOpenChange } = open()
    const box = await screen.findByRole('combobox', { name: 'Pick a work' })
    await screen.findByRole('option', { name: /Harbour Lights/ })

    typeInto(box, 'harbour')
    await waitFor(() =>
      expect(screen.getByRole('option', { name: /Harbour Lights/ })).toHaveAttribute(
        'data-highlighted',
      ),
    )
    fireEvent.keyDown(box, { key: 'Enter', code: 'Enter' })

    await waitFor(() => expect(onPick).toHaveBeenCalledTimes(1))
    expect(onPick.mock.calls[0]?.[0]).toMatchObject({ title: 'Harbour Lights' })
    expect(onOpenChange).toHaveBeenCalledWith(false)
  })

  it('takes nothing on Enter while nothing is typed and no row is lit', async () => {
    const { onPick } = open()
    const box = await screen.findByRole('combobox', { name: 'Pick a work' })
    await screen.findByRole('option', { name: /Harbour Lights/ })

    fireEvent.keyDown(box, { key: 'Enter', code: 'Enter' })

    expect(onPick).not.toHaveBeenCalled()
  })
})
