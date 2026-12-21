import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { CloudStatus, Transfer } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, filesConfig, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The cloud in the title bar (v0.261): a space that keeps its files in a
 * cloud says, on every screen, whether everything is there, how many files
 * are on their way, what failed, or that the queue is held still - and the
 * queue opens under the button, with the way to hold it and to call it off.
 */

let backend: Backend
let workspace: Studio
let status: CloudStatus
let transfers: Transfer[]

const waiting = (id: string, name: string): Transfer => ({
  id,
  written: `Dusk/raw/${name}`,
  direction: 'up',
  free: false,
  size: 4_000_000,
  state: 'waiting',
})

beforeEach(() => {
  workspace = studio()
  workspace.profile.config = {
    ...workspace.profile.config,
    files: {
      ...filesConfig(),
      cloud: {
        plugin: 'kilna-plugin-mega',
        folder: '/kilna/Dawn Chorus',
        freed: 'recycleBin',
        rules: [],
        automatic: false,
        sendNew: true,
        copies: { onDisk: 2, days: 30 },
      },
    },
  }
  transfers = [waiting('t1', 'take 1.wav'), waiting('t2', 'take 2.wav')]
  status = {
    placed: true,
    send_new: true,
    paused: false,
    all_there: false,
    waiting: 2,
    bytes: 8_000_000,
    failed: 0,
  }
  backend = mockBackend({
    ...answersFor(workspace),
    cloud_status: () => status,
    cloud_transfers: () => transfers,
    cloud_pause: ({ paused }) => {
      status = { ...status, paused: paused as boolean }
      return null
    },
    cloud_try_now: () => {
      status = { ...status, stalled: undefined }
      return null
    },
    cloud_cancel_all: () => {
      const count = transfers.length
      transfers = []
      // The next look at the folder finds it whole again.
      status = { ...status, waiting: 0, bytes: 0, all_there: true }
      return count
    },
  })
})

const cloudButton = () => screen.findByRole('button', { name: /^Cloud:/ })

describe('the cloud in the title bar', () => {
  it('counts what is on its way, and holds the queue still from under it', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    const button = await cloudButton()
    expect(button).toHaveAccessibleName('Cloud: 2 files on the way (7.6 MB)')

    fireEvent.click(button)
    const panel = await screen.findByRole('dialog', { name: en.cloudBar.title })
    expect(await within(panel).findByText('take 1.wav')).toBeInTheDocument()
    fireEvent.click(within(panel).getByRole('button', { name: en.cloudSettings.pause }))
    await settled(client)

    expect(backend.argsOf('cloud_pause')).toEqual([{ paused: true }])
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /^Cloud: held still/ })).toBeInTheDocument(),
    )
    expect(within(panel).getByRole('button', { name: en.cloudSettings.goOn })).toBeInTheDocument()
  })

  it('asks before it calls the whole queue off, and says the next look asks again', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    fireEvent.click(await cloudButton())
    const panel = await screen.findByRole('dialog', { name: en.cloudBar.title })
    fireEvent.click(await within(panel).findByRole('button', { name: en.cloudSettings.cancelAll }))

    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent(en.cloudSettings.cancelAllBodySending)
    expect(backend.argsOf('cloud_cancel_all')).toEqual([])
    fireEvent.click(within(question).getByRole('button', { name: en.cloudSettings.cancelAll }))
    await settled(client)

    expect(backend.argsOf('cloud_cancel_all')).toHaveLength(1)
    await waitFor(() =>
      expect(
        screen.getByRole('button', { name: 'Cloud: everything is there' }),
      ).toBeInTheDocument(),
    )
  })

  it('says what failed before what waits', async () => {
    status = { ...status, failed: 1 }
    const { client } = renderApp('/dashboard')
    await settled(client)
    expect(await cloudButton()).toHaveAccessibleName('Cloud: 1 failed, 2 on the way')
  })

  it('says once why nothing can be carried, and tries again on the word', async () => {
    status = {
      ...status,
      stalled: {
        key: 'refusal.plugin.notInstalled',
        params: { plugin: 'kilna-plugin-mega' },
      },
    }
    const { client } = renderApp('/dashboard')
    await settled(client)
    const button = await cloudButton()
    expect(button).toHaveAccessibleName('Cloud: cannot carry files, 2 wait')

    fireEvent.click(button)
    const panel = await screen.findByRole('dialog', { name: en.cloudBar.title })
    const said = await within(panel).findByRole('status')
    expect(said).toHaveTextContent(
      en.refusal.plugin.notInstalled.replace('{{plugin}}', 'kilna-plugin-mega'),
    )
    // The files themselves are not failed for it.
    expect(within(panel).queryByRole('button', { name: /^Try \d+ failed again/ })).toBeNull()
    fireEvent.click(within(said).getByRole('button', { name: en.cloudSettings.tryNow }))
    await settled(client)

    expect(backend.argsOf('cloud_try_now')).toHaveLength(1)
    await waitFor(() =>
      expect(
        screen.getByRole('button', { name: 'Cloud: 2 files on the way (7.6 MB)' }),
      ).toBeInTheDocument(),
    )
  })

  it('says a count past two digits as 99+, not as 99', async () => {
    status = { ...status, failed: 101 }
    const { client } = renderApp('/dashboard')
    await settled(client)
    expect(await cloudButton()).toHaveTextContent('99+')
  })

  it('is not drawn for a space without a cloud', async () => {
    workspace.profile.config = { ...workspace.profile.config, files: filesConfig() }
    const { client } = renderApp('/dashboard')
    await settled(client)
    expect(screen.queryByRole('button', { name: /^Cloud:/ })).toBeNull()
    expect(backend.argsOf('cloud_status')).toEqual([])
  })
})
