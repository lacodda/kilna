import { afterEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { WhatWorked } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'

/*
 * What worked, on the dashboard (v0.180, FR-22 22.1 p.3): the genres and the
 * themes that did better than usual, once there are numbers to say so.
 */

afterEach(() => {
  vi.restoreAllMocks()
})

async function open(found: WhatWorked) {
  const space = studio()
  space.profile.config.dashboard = { side: [{ id: 'worked' }] }
  mockBackend({ ...answersFor(space), what_worked: () => found })
  const { client } = renderApp('/dashboard')
  await settled(client)
}

describe('what worked', () => {
  it('names the values that did better than usual, and leads to the next month', async () => {
    await open({
      releases: 12,
      read_at: '2026-09-10T10:00:00.000Z',
      groups: [
        { label: { en: 'Genre' }, values: [{ name: 'Synthwave', times: 2.5, works: 3 }] },
        { label: null, values: [{ name: 'the sea', times: 1.4, works: 2 }] },
      ],
    } as WhatWorked)

    const heading = await screen.findByRole('heading', { name: 'What worked' })
    const widget = within(heading.closest('header')!.parentElement!)
    expect(widget.getByRole('heading', { name: 'Genre' })).toBeInTheDocument()
    expect(widget.getByRole('heading', { name: 'Themes' })).toBeInTheDocument()
    expect(widget.getByText('Synthwave').closest('li')!.textContent).toBe('Synthwave3 works×2.5')
    fireEvent.click(widget.getByRole('button', { name: 'Plan the next month' }))
    expect(await screen.findByRole('button', { name: 'Next month' })).toBeInTheDocument()
  })

  it('says what is missing when the numbers say nothing yet', async () => {
    await open({ releases: 2, read_at: null, groups: [] })
    expect(await screen.findByText(/Nothing stands out yet/)).toBeInTheDocument()
  })

  it('is absent before an export was read', async () => {
    await open({ releases: 0, read_at: null, groups: [] })
    expect(screen.queryByRole('heading', { name: 'What worked' })).toBeNull()
  })
})
