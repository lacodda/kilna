import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { OutsideWorks, Transfer } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What the cloud holds outside the works' folders (v0.262): a library a
 * channel shares, a tool's covers - recorded by taking stock, and until now
 * shown nowhere. Each folder counts its files, opens to list them, and
 * brings back what only the cloud holds.
 */

const ROOT = 'C:/Channels/Dusk'

let backend: Backend
let outside: OutsideWorks
let transfers: Transfer[]

const mark = (relative: string, standing: 'up' | 'changed' | 'onlyThere', size = 1_000_000) => ({
  path: `${ROOT}/${relative}`,
  relative,
  size,
  standing,
})

beforeEach(() => {
  outside = {
    on: true,
    root: true,
    marks: [
      mark('_shared/characters/Onety.png', 'onlyThere'),
      mark('_shared/characters/Twoty.png', 'onlyThere'),
      mark('_shared/characters/sheet.txt', 'up', 2_000),
      mark('covers/v1.jpg', 'up'),
    ],
  }
  transfers = []
  backend = mockBackend({
    ...answersFor(studio()),
    cloud_outside_works: () => outside,
    cloud_transfers: () => transfers,
    cloud_fetch: ({ paths }) => {
      const asked = paths as string[]
      transfers = asked.map((path, at) => ({
        id: `t${at}`,
        written: path.slice(ROOT.length + 1),
        direction: 'down',
        free: false,
        size: 1_000_000,
        state: 'waiting',
        path,
      }))
      return { count: asked.length, bytes: asked.length * 1_000_000, skipped: [] }
    },
  })
})

describe('the cloud outside the works', () => {
  it('stands as the tree of its folders, and brings back what only the cloud holds', async () => {
    const { client } = renderApp('/cloud')
    await settled(client)

    // The top of the tree: a folder counts everything under it.
    const shared = await screen.findByRole('button', { name: /^_shared/ })
    expect(shared).toHaveTextContent('3 files')
    expect(shared).toHaveTextContent('2 only in the cloud')
    expect(screen.getByRole('button', { name: /^covers/ })).not.toHaveTextContent('only in')
    // Closed, nothing under it is listed.
    expect(screen.queryByRole('button', { name: /^characters/ })).toBeNull()

    fireEvent.click(shared)
    fireEvent.click(await screen.findByRole('button', { name: /^characters/ }))
    const listed = await screen.findByRole('list', { name: '_shared/characters' })
    expect(within(listed).getByText('Onety.png')).toBeInTheDocument()
    expect(within(listed).getAllByRole('img', { name: /^Only in the cloud/ })).toHaveLength(2)
    expect(within(listed).getByRole('img', { name: en.cloud.mark.up })).toBeInTheDocument()

    // A folder's files are asked about first, by count and weight.
    fireEvent.click(screen.getByRole('button', { name: 'Download 2 files of _shared' }))
    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent('Download 2 files (1.9 MB)?')
    expect(backend.argsOf('cloud_fetch')).toEqual([])
    fireEvent.click(within(question).getByRole('button', { name: en.cloud.download }))
    await settled(client)
    expect(backend.argsOf('cloud_fetch')).toEqual([
      {
        paths: [`${ROOT}/_shared/characters/Onety.png`, `${ROOT}/_shared/characters/Twoty.png`],
        language: 'en',
      },
    ])
    // Asked for, they are on their way: neither press offers them again.
    expect(
      await within(listed).findAllByRole('img', { name: en.cloud.mark.waitingDown }),
    ).toHaveLength(2)
    expect(screen.queryByRole('button', { name: /^Download 2 files/ })).toBeNull()
    expect(within(listed).queryByRole('button', { name: /^Download Onety/ })).toBeNull()
  })

  it('brings one file back without asking', async () => {
    const { client } = renderApp('/cloud')
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: /^_shared/ }))
    fireEvent.click(await screen.findByRole('button', { name: /^characters/ }))
    fireEvent.click(await screen.findByRole('button', { name: 'Download Twoty.png' }))
    await settled(client)
    expect(backend.argsOf('cloud_fetch')).toEqual([
      { paths: [`${ROOT}/_shared/characters/Twoty.png`], language: 'en' },
    ])
  })

  it('says when the cloud holds nothing outside the works', async () => {
    outside = { on: true, root: true, marks: [] }
    const { client } = renderApp('/cloud')
    await settled(client)
    expect(await screen.findByText(en.cloudOutside.noneTitle)).toBeInTheDocument()
  })
})
