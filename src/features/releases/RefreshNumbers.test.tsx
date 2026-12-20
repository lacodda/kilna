import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import type { NumbersRead } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import type { Publisher } from '@/lib/publishers'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend, type Handler } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { RefreshNumbers } from './RefreshNumbers'

/*
 * A release's numbers read by the plugin its door goes out through (v0.227,
 * ADR 0126): nothing is read until the person says so, and what was read is
 * kept at once - said with what the plugin could not read.
 */

const DEMO: Publisher = {
  executable: 'kilna-plugin-demo',
  service: 'Demo',
  offers: ['check', 'numbers'],
}

const fill = (text: string, values: Record<string, string | number>) =>
  text.replace(/\{\{(\w+)\}\}/g, (_, key: string) => String(values[key] ?? ''))

function mount(answers: Record<string, Handler>, release?: { id: string; title: string }) {
  const workspace = studio()
  const backend = mockBackend({ ...answersFor(workspace), ...answers })
  const onClose = vi.fn()
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <RefreshNumbers publisher={DEMO} release={release} onClose={onClose} />
      </ProfileContext.Provider>
    </Providers>,
  )
  return { backend, onClose }
}

describe('numbers read through a plugin', () => {
  it('reads nothing until asked, then says what it kept and what it could not read', async () => {
    const { backend } = mount({
      refresh_numbers: () =>
        ({
          releases: 3,
          kept: 2,
          changed: [
            {
              release: 'r1',
              title: 'Dawn',
              now: { state: 'private', since: '2027-01-15' },
            },
          ],
          left: [{ title: 'Noon', why: 'not on the channel', release: 'r3' }],
          message: 'Watch time needs the analytics turned on.',
        }) satisfies NumbersRead,
    })

    expect(backend.argsOf('refresh_numbers')).toEqual([])
    fireEvent.click(screen.getByRole('button', { name: en.publish.numbers.go }))

    expect(
      await screen.findByText(fill(en.publish.numbers.kept, { n: 2, of: 3 })),
    ).toBeInTheDocument()
    expect(screen.getByText('Watch time needs the analytics turned on.')).toBeInTheDocument()
    expect(screen.getByText('Noon')).toBeInTheDocument()
    // Closed there since: said with the numbers that came with it (v0.249).
    expect(screen.getByText('Dawn')).toBeInTheDocument()
    expect(backend.argsOf('refresh_numbers')).toHaveLength(1)
    expect(backend.argsOf('refresh_numbers')[0]).toMatchObject({
      executable: DEMO.executable,
      release: null,
    })
    expect(screen.queryByRole('button', { name: en.publish.numbers.go })).toBeNull()
  })

  it('reads one release alone, named', async () => {
    const { backend } = mount(
      {
        refresh_numbers: () =>
          ({ releases: 1, kept: 1, changed: [], left: [] }) satisfies NumbersRead,
      },
      { id: 'r1', title: 'Dawn' },
    )

    expect(
      screen.getByText(fill(en.publish.numbers.bodyOne, { service: 'Demo', title: 'Dawn' })),
    ).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: en.publish.numbers.go }))
    expect(
      await screen.findByText(fill(en.publish.numbers.kept, { n: 1, of: 1 })),
    ).toBeInTheDocument()
    expect(backend.argsOf('refresh_numbers')[0]).toMatchObject({ release: 'r1' })
  })

  it('says why it stopped, and can be asked again', async () => {
    mount({
      refresh_numbers: () =>
        Promise.reject({
          kind: 'refused',
          code: 'plugin.quotaSpent',
          message: 'The day’s allowance is spent until 04:00.',
          params: { message: 'The day’s allowance is spent until 04:00.' },
        }),
    })

    fireEvent.click(screen.getByRole('button', { name: en.publish.numbers.go }))

    expect(await screen.findByText('The day’s allowance is spent until 04:00.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.publish.numbers.go })).toBeEnabled()
  })
})
