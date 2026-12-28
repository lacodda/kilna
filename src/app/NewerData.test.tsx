import { afterEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import { NewerData } from '@/app/NewerData'
import { Providers } from '@/app/Providers'
import type { StartRefusal } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend, type Handler } from '@/test/backend'

const REFUSAL: StartRefusal = {
  openedBy: '2.0.0-alpha.3',
  early: true,
  space: 'Quiet harbour',
  copiedAt: `${new Date().getFullYear()}-01-14T10:00:00Z`,
  installs: true,
}

/** Never answered: the kilna it was asked of is gone by then. */
const gone = () => new Promise<never>(() => undefined)

function open(over: Partial<StartRefusal> = {}, answers: Record<string, Handler> = {}) {
  const backend = mockBackend(answers)
  render(
    <Providers client={createQueryClient()}>
      <NewerData refusal={{ ...REFUSAL, ...over }} />
    </Providers>,
  )
  return backend
}

const way = (name: string) => within(screen.getByRole('region', { name }))

afterEach(() => {
  vi.restoreAllMocks()
})

describe('the data of a newer kilna', () => {
  it('says what happened, and asks the backend for nothing else', () => {
    const backend = open()
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(
      'This data was opened by kilna 2.0.0-alpha.3',
    )
    expect(screen.getByText(/The space “Quiet harbour” stayed as it was/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Open the copy of January 14' })).toBeEnabled()
    expect(backend.unanswered).toEqual([])
  })

  it('opens the copy once', async () => {
    const backend = open({}, { go_back_to_copies: gone })
    fireEvent.click(screen.getByRole('button', { name: /Open the copy/ }))
    await waitFor(() => expect(backend.argsOf('go_back_to_copies')).toHaveLength(1))
    // Nothing else is to be pressed while the files change places.
    for (const button of within(screen.getByRole('main')).getAllByRole('button')) {
      expect(button).toBeDisabled()
    }
  })

  it('says why the copy was not opened, and lets it be tried again', async () => {
    open(
      {},
      {
        go_back_to_copies: () => {
          throw {
            kind: 'refused',
            message: 'in use',
            code: 'back.inUse',
            params: { path: 'C:/spaces/kilna.db' },
          }
        },
      },
    )
    fireEvent.click(screen.getByRole('button', { name: /Open the copy/ }))
    expect(await way('Stay on the stable version').findByRole('alert')).toHaveTextContent(
      'Another program is at “C:/spaces/kilna.db”.',
    )
    expect(screen.getByRole('button', { name: /Open the copy/ })).toBeEnabled()
  })

  it('brings the alpha back, showing how far it is', async () => {
    const backend = open({}, { take_newer_kilna: gone })
    fireEvent.click(screen.getByRole('button', { name: 'Install the alpha' }))
    await waitFor(() => expect(backend.argsOf('take_newer_kilna')).toEqual([{ early: true }]))
    await act(() => emit('app:update-progress', 0.5))
    await waitFor(() =>
      expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '50'),
    )
  })

  it('offers no copy where there is none, and no alpha where there was none', () => {
    open({ openedBy: null, early: false, space: null, copiedAt: null, installs: false })
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(
      'This data was opened by a newer kilna',
    )
    expect(screen.queryByRole('button', { name: /copy/ })).toBeNull()
    // But for its own number, which may be an alpha's.
    expect(document.body.textContent?.replaceAll(__APP_VERSION__, '')).not.toMatch(/alpha/i)
    // A copy of kilna nobody installed is replaced by hand.
    expect(
      way('Go back to the newer version').getByRole('button', { name: 'Open the releases' }),
    ).toBeEnabled()
  })
})
