import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { MemoryRouter } from 'react-router'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import type { Diagnostics, UpdateChannel, UpdateCheck } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend, type Backend } from '@/test/backend'
import { answersFor, NOW, studio } from '@/test/workspace'
import { AboutSection } from '@/features/settings/AboutSection'
import { issueFor } from '@/components/ErrorBoundary'

/*
 * About kilna and what to send when something breaks (v0.162): the version,
 * a check for updates on a press, the diagnostics copied as one text, and a
 * crash's issue written without the person's home in it.
 */

const FOUND: Diagnostics = {
  version: '0.162.0',
  os: 'windows',
  arch: 'x86_64',
  webview: '131.0',
  cli: '2.1.306',
  errors: [],
}

let backend: Backend

const STABLE: UpdateChannel = { channel: 'stable', early: false, next: 2, stable: '1.41.0' }

/** The page, on the channel `on`: a choice changes what the core answers next. */
function mount(update: UpdateCheck, on: UpdateChannel = STABLE) {
  backend = mockBackend({
    ...answersFor(studio()),
    diagnostics: () => FOUND,
    diagnostics_text: () => 'kilna 0.162.0\nSystem: windows (x86_64)\n',
    check_update: () => update,
    update_channel: () => on,
    set_update_channel: (args) => {
      on = { ...on, channel: (args as { channel: UpdateChannel['channel'] }).channel }
      return on
    },
  })
  render(
    <Providers client={createQueryClient()}>
      <MemoryRouter>
        <AboutSection />
      </MemoryRouter>
    </Providers>,
  )
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  Object.assign(navigator, { clipboard: { writeText: vi.fn(() => Promise.resolve()) } })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** Nobody could say what is out. */
const SILENT: UpdateCheck = { current: '0.162.0', latest: null, url: null, newer: false }

describe('about kilna', () => {
  it('says the version and the machine, and copies the diagnostics on a press', async () => {
    mount({ current: '0.162.0', latest: '0.162.0', url: null, newer: false })
    expect(await screen.findByText('kilna 0.162.0')).toBeInTheDocument()
    expect(
      screen.getByText('windows (x86_64) · WebView 131.0 · Claude Code 2.1.306'),
    ).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Copy the diagnostics' }))
    await waitFor(() =>
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith(
        'kilna 0.162.0\nSystem: windows (x86_64)\n',
      ),
    )
  })

  it('leads to what a newer version brings when one is out', async () => {
    mount({
      current: '0.162.0',
      latest: '0.163.0',
      url: 'https://github.com/lacodda/kilna/releases/tag/v0.163.0',
      newer: true,
    })
    fireEvent.click(await screen.findByRole('button', { name: 'Check for updates' }))
    await waitFor(() => expect(backend.argsOf('check_update')).toHaveLength(1))
    backend.answer('new_kilna', () => ({
      version: '0.163.0',
      notes: 'Mended.',
      installs: true,
      page: 'https://github.com/lacodda/kilna/releases/tag/v0.163.0',
    }))
    backend.answer('activity', () => ({ running: 0, queued: 0 }))
    fireEvent.click(await screen.findByRole('button', { name: 'What’s new in 0.163.0' }))
    expect(await screen.findByText('Mended.')).toBeInTheDocument()
  })

  it('says so when nothing answers', async () => {
    mount(SILENT)
    fireEvent.click(await screen.findByRole('button', { name: 'Check for updates' }))
    expect(await screen.findByText(/offline, or the page is down/)).toBeInTheDocument()
  })

  it('writes a crash’s issue with no home folder in it', () => {
    const error = new Error('cannot read C:\\Users\\someone\\media\\a.mp4')
    error.stack = 'Error: x\n    at Screen (C:/Users/someone/app/index.js:1:1)'
    const link = decodeURIComponent(issueFor(error))
    expect(link.startsWith('https://github.com/lacodda/kilna/issues/new?')).toBe(true)
    expect(link).not.toContain('someone')
    expect(link).toContain('~')
  })
})

describe('the update channel (v1.38)', () => {
  const none: UpdateCheck = {
    current: '1.41.0',
    latest: '1.41.0',
    url: null,
    newer: false,
  }

  it('asks before the alpha, and brings what is new there once it is chosen', async () => {
    mount(none)
    fireEvent.click(await screen.findByRole('radio', { name: 'Alpha' }))
    const asked = await screen.findByRole('dialog', { name: 'Go over to the alpha?' })
    expect(asked).toHaveTextContent('The stable version cannot read a space the alpha has opened.')
    expect(backend.argsOf('set_update_channel')).toHaveLength(0)

    backend.answer('check_update', () => ({
      current: '1.41.0',
      latest: '2.0.0-alpha.1',
      url: null,
      newer: true,
    }))
    fireEvent.click(within(asked).getByRole('button', { name: 'Go over to the alpha' }))
    expect(
      await screen.findByRole('button', { name: 'What’s new in 2.0.0-alpha.1' }),
    ).toBeInTheDocument()
    expect(backend.argsOf('set_update_channel')).toEqual([{ channel: 'alpha' }])
    expect(screen.getByRole('radio', { name: 'Alpha' })).toBeChecked()
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('says so when nothing answers of the alpha just chosen', async () => {
    mount(none)
    fireEvent.click(await screen.findByRole('radio', { name: 'Alpha' }))
    const asked = await screen.findByRole('dialog')
    backend.answer('check_update', () => SILENT)
    fireEvent.click(within(asked).getByRole('button', { name: 'Go over to the alpha' }))
    expect(await screen.findByText(/offline, or the page is down/)).toBeInTheDocument()
  })

  it('leaves the channel as it was when the question is turned down', async () => {
    mount(none)
    fireEvent.click(await screen.findByRole('radio', { name: 'Alpha' }))
    const asked = await screen.findByRole('dialog')
    fireEvent.click(within(asked).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(screen.getByRole('radio', { name: 'Stable' })).toBeChecked()
    expect(backend.argsOf('set_update_channel')).toHaveLength(0)
  })

  it('says why an alpha stays where it is once the stable channel is chosen', async () => {
    mount(
      { current: '2.0.0-alpha.2', latest: '1.41.0', url: null, newer: false },
      { ...STABLE, channel: 'alpha', early: true },
    )
    expect(await screen.findByText('alpha')).toBeInTheDocument()
    // No question on the way back, and none on returning to it: the spaces
    // are the alpha's already.
    fireEvent.click(screen.getByRole('radio', { name: 'Stable' }))
    expect(await screen.findByText(/^kilna stays at .* until 2\.0\.0 is out$/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Download 1.41.0' })).toBeInTheDocument()
    expect(
      screen.getByRole('button', { name: 'Show the copies before the alpha' }),
    ).toBeInTheDocument()
    fireEvent.click(screen.getByRole('radio', { name: 'Alpha' }))
    await waitFor(() => expect(screen.getByRole('radio', { name: 'Alpha' })).toBeChecked())
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })
})
