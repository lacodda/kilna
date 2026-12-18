import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import type { PinsRun } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import type { Publisher } from '@/lib/publishers'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend, type Handler } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { PostPins } from './PostPins'

/*
 * Each release's pinned comment, put up through the plugin it goes out
 * through (v0.229, ADR 0128): looked for once, when the dialog opens, and
 * only what the person leaves ticked put up - each new one opened where it
 * stands, to be pinned by hand.
 */

const DEMO: Publisher = {
  executable: 'kilna-plugin-demo',
  service: 'Demo',
  offers: ['check', 'pins'],
}

const said = (text: string, count: number) => text.replace('{{count}}', String(count))

const LOOKED: PinsRun = {
  releases: 4,
  pins: [
    { release: 'r1', title: 'Dawn', how: 'post', text: 'Listen loud.' },
    {
      release: 'r2',
      title: 'Dusk',
      how: 'change',
      text: 'New words.',
      comment: 'C2',
      was: 'Old words.',
    },
    { release: 'r3', title: 'Noon', how: 'found', text: 'Up already.', comment: 'C3' },
  ],
  kept: 1,
  left: [{ title: 'Night', why: 'Not public yet', release: 'r4' }],
  message: 'Each costs 50 units.',
}

function mount(answers: Record<string, Handler>) {
  const workspace = studio()
  const backend = mockBackend({ ...answersFor(workspace), ...answers })
  const onClose = vi.fn()
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <PostPins publisher={DEMO} onClose={onClose} />
      </ProfileContext.Provider>
    </Providers>,
  )
  return { backend, onClose }
}

describe('pinned comments put up through a plugin', () => {
  it('looks once, puts up only what is left ticked, and opens each new one to pin', async () => {
    const { backend } = mount({
      'plugin:opener|open_url': () => null,
      look_pins: () => LOOKED,
      put_pins: () =>
        ({
          releases: 4,
          pins: [
            {
              release: 'r1',
              title: 'Dawn',
              how: 'posted',
              text: 'Listen loud.',
              comment: 'C1',
              url: 'https://demo.example/c1',
            },
          ],
          kept: 1,
          left: [],
        }) satisfies PinsRun,
    })

    expect(
      await screen.findByText(
        `${said(en.publish.pins.choose_other, 2)} ${said(en.publish.pins.found_one, 1)}`,
      ),
    ).toBeInTheDocument()
    expect(
      screen.getByText(en.publish.pins.was.replace('{{text}}', 'Old words.')),
    ).toBeInTheDocument()
    expect(screen.getByText('Each costs 50 units.')).toBeInTheDocument()
    expect(screen.getByText('Night')).toBeInTheDocument()
    expect(screen.queryByText('Up already.')).toBeNull()
    expect(backend.argsOf('look_pins')).toHaveLength(1)
    expect(backend.argsOf('put_pins')).toEqual([])

    fireEvent.click(screen.getByRole('checkbox', { name: /Dusk/ }))
    fireEvent.click(screen.getByRole('button', { name: said(en.publish.pins.go_one, 1) }))

    expect(await screen.findByText(said(en.publish.pins.posted_one, 1))).toBeInTheDocument()
    expect(backend.argsOf('put_pins')[0]).toMatchObject({
      executable: DEMO.executable,
      chosen: [{ release: 'r1', how: 'post' }],
    })
    fireEvent.click(screen.getByRole('button', { name: en.publish.pins.open }))
    await waitFor(() =>
      expect(backend.argsOf('plugin:opener|open_url')[0]).toMatchObject({
        url: 'https://demo.example/c1',
      }),
    )
  })

  it('says when every pinned comment is up already, and offers nothing to put up', async () => {
    mount({
      look_pins: () =>
        ({
          releases: 2,
          pins: [{ release: 'r3', title: 'Noon', how: 'found', text: 'Up.', comment: 'C3' }],
          kept: 1,
          left: [],
        }) satisfies PinsRun,
    })

    expect(
      await screen.findByText(
        `${en.publish.pins.none.replace('{{service}}', 'Demo')} ${said(en.publish.pins.found_one, 1)}`,
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Put up/ })).toBeNull()
  })
})
