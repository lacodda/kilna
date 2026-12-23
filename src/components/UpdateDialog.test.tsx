import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * kilna updating itself (v1.28, ADR 0185): said quietly beside the version,
 * and installed only on a press that knows what it brings and what it ends.
 */

const NOTES = '## 1.10.0 - 2027-01-02\n\n### Features\n- Turn the tide'

let backend: Backend

const open = async (installs: boolean, running = 0) => {
  backend = mockBackend({
    ...answersFor(studio()),
    list_updates: () => [{ name: 'kilna', version: '1.10.0', url: 'https://example.test/v1.10.0' }],
    new_kilna: () => ({ version: '1.10.0', notes: NOTES, installs }),
    activity: () => ({ running, queued: 0 }),
    update_kilna: () => undefined,
  })
  const { client } = renderApp('/')
  fireEvent.click(await screen.findByRole('button', { name: '1.10.0' }))
  const dialog = await screen.findByRole('dialog', { name: 'kilna 1.10.0' })
  await settled(client)
  return within(dialog)
}

beforeEach(() => {
  localStorage.clear()
})

describe('a newer kilna', () => {
  it('shows what it brings, and installs on the press', async () => {
    const dialog = await open(true)
    expect(dialog.getByText('Turn the tide')).toBeVisible()
    expect(dialog.queryByRole('status')).toBeNull()
    expect(backend.argsOf('update_kilna')).toEqual([])
    fireEvent.click(dialog.getByRole('button', { name: en.update.install }))
    await waitFor(() => expect(backend.argsOf('update_kilna')).toHaveLength(1))
  })

  it('says why it did not come, and stays to be pressed again', async () => {
    const dialog = await open(true)
    backend.answer('update_kilna', () => {
      throw { kind: 'refused', code: 'update.notSigned', message: '' }
    })
    fireEvent.click(dialog.getByRole('button', { name: en.update.install }))
    expect(await dialog.findByRole('alert')).toHaveTextContent(en.refusal.update.notSigned)
    expect(dialog.getByRole('button', { name: en.update.install })).toBeEnabled()
  })

  it('says what it would stop', async () => {
    const dialog = await open(true, 2)
    expect(dialog.getByText(en.update.going_other.replace('{{count}}', '2'))).toBeVisible()
  })

  it('offers the page to a copy no installer put there', async () => {
    const dialog = await open(false)
    expect(dialog.getByText(en.update.byHand)).toBeVisible()
    expect(dialog.queryByRole('button', { name: en.update.install })).toBeNull()
    expect(
      dialog.getByRole('button', { name: en.about.download.replace('{{version}}', '1.10.0') }),
    ).toBeVisible()
  })
})
