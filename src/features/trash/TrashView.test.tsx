import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { Deletion } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The trash's actions are words, and a restore that cannot happen says why.
 *
 * Until v0.79 a row ended in two unnamed icons, and the one that could not
 * restore was a native disabled button whose tooltip nobody could raise: a
 * version whose work was also in the trash simply did nothing, with no word
 * about the work it was waiting for. These walk the rows against the mocked
 * backend only - purging for real deletes the files a work names.
 */

const GONE = 'w-low-tide'

/** A work in the trash, and a version of it that cannot come back before it. */
const trashed: Deletion[] = [
  {
    id: 'd-work',
    entity: 'work',
    entity_id: GONE,
    label: 'Low Tide',
    origin: null,
    work_id: GONE,
    reason: 'manual',
    deleted_at: NOW,
    restorable: true,
  },
  {
    id: 'd-draft',
    entity: 'version',
    entity_id: 'v-low-tide-3',
    label: 'Third pass',
    origin: 'Low Tide',
    work_id: GONE,
    reason: 'manual',
    deleted_at: NOW,
    restorable: false,
  },
]

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  workspace.deletions = [...trashed, ...workspace.deletions]
  backend = mockBackend({
    ...answersFor(workspace),
    restore_deletion: () => null,
    purge_deletion: () => null,
    restore_deletions: ({ ids }) => ({ changed: (ids as string[]).length, skipped: [] }),
    purge_deletions: ({ ids }) => (ids as string[]).length,
  })
})

afterEach(() => {
  vi.useRealTimers()
})

/** The table row that names `label`. */
async function rowOf(label: string): Promise<HTMLElement> {
  const main = await screen.findByRole('main')
  const cell = await within(main).findByText(label, { exact: true })
  return cell.closest('tr')!
}

describe('the trash', () => {
  it('says where a version came from, and why it cannot come back yet', async () => {
    const { client } = renderApp('/trash')
    await settled(client)
    const row = await rowOf('Third pass')

    expect(within(row).getByText('· from “Low Tide”')).toBeInTheDocument()
    const restore = within(row).getByRole('button', { name: en.trash.restore })
    // Reachable - by Tab and by the pointer - and inert, with the reason as
    // its description rather than a tooltip on a dead button.
    expect(restore).not.toBeDisabled()
    expect(restore).toHaveAttribute('aria-disabled', 'true')
    expect(restore).toHaveAccessibleDescription(en.error.notRestorable)

    fireEvent.click(restore)
    await settled(client)
    expect(backend.argsOf('restore_deletion')).toEqual([])
  })

  it('restores a row that can come back', async () => {
    const { client } = renderApp('/trash')
    await settled(client)
    const row = await rowOf('Low Tide')

    fireEvent.click(within(row).getByRole('button', { name: en.trash.restore }))
    await settled(client)

    expect(backend.argsOf('restore_deletion')).toEqual([{ id: 'd-work' }])
  })

  it('finds an entry by its name or its work, and narrows to a kind (v0.197)', async () => {
    const { client } = renderApp('/trash')
    await settled(client)
    const main = await screen.findByRole('main')
    await rowOf('An old idea')

    fireEvent.change(screen.getByRole('textbox', { name: en.trash.search }), {
      target: { value: 'low tide' },
    })
    // The work by its name, and its version by the work it came from.
    await vi.waitFor(() => expect(within(main).queryByText('An old idea')).toBeNull())
    expect(within(main).getByText('Low Tide', { exact: true })).toBeInTheDocument()
    expect(within(main).getByText('Third pass')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${en.trash.entity.version}`) }))
    await vi.waitFor(() => expect(within(main).queryByText('Low Tide', { exact: true })).toBeNull())
    expect(within(main).getByText('Third pass')).toBeInTheDocument()

    fireEvent.change(screen.getByRole('textbox', { name: en.trash.search }), {
      target: { value: 'nothing by this name' },
    })
    expect(await within(main).findByText(en.trash.noMatches)).toBeInTheDocument()
    fireEvent.click(within(main).getByRole('button', { name: en.trash.showAll }))
    expect(await within(main).findByText('An old idea')).toBeInTheDocument()
    expect(screen.getByRole('textbox', { name: en.trash.search })).toHaveValue('')
  })

  it('asks before it deletes anything for good', async () => {
    const { client } = renderApp('/trash')
    await settled(client)
    const row = await rowOf('An old idea')

    // Apart from Restore since v0.239: behind the row's own menu.
    expect(within(row).queryByRole('button', { name: en.trash.purge })).toBeNull()
    fireEvent.click(within(row).getByRole('button', { name: /^More for/ }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.trash.purge }))
    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent('Delete “An old idea” for good?')
    expect(backend.argsOf('purge_deletion')).toEqual([])

    fireEvent.click(within(question).getByRole('button', { name: en.trash.purge }))
    await settled(client)
    expect(backend.argsOf('purge_deletion')).toEqual([{ id: 'd-old-note' }])
  })

  // Walk of 19.12 (v0.239): what one press had thrown away came back a row at
  // a time.
  it('brings back what is ticked with one press, a version with its work', async () => {
    const { client } = renderApp('/trash')
    await settled(client)
    const tick = async (label: string) =>
      fireEvent.click(within(await rowOf(label)).getByRole('checkbox'))
    expect(screen.queryByRole('toolbar', { name: en.trash.bulk })).toBeNull()
    await tick('Third pass')
    await tick('Low Tide')

    const bar = screen.getByRole('toolbar', { name: en.trash.bulk })
    expect(within(bar).getByText('2 chosen')).toBeInTheDocument()
    fireEvent.click(within(bar).getByRole('button', { name: en.trash.restore }))
    await settled(client)
    expect(backend.argsOf('restore_deletions')).toEqual([{ ids: ['d-work', 'd-draft'] }])
    expect(screen.queryByRole('toolbar', { name: en.trash.bulk })).toBeNull()
  })

  it('asks once before it deletes what is ticked for good', async () => {
    const { client } = renderApp('/trash')
    await settled(client)
    await rowOf('Low Tide')
    fireEvent.click(screen.getByRole('checkbox', { name: en.trash.selectAll }))
    const bar = screen.getByRole('toolbar', { name: en.trash.bulk })
    fireEvent.click(within(bar).getByRole('button', { name: en.trash.purge }))
    const question = await screen.findByRole('alertdialog')
    expect(backend.argsOf('purge_deletions')).toEqual([])
    fireEvent.click(within(question).getByRole('button', { name: en.trash.purge }))
    await settled(client)
    const [sent] = backend.argsOf('purge_deletions') as { ids: string[] }[]
    expect(sent!.ids).toEqual(expect.arrayContaining(['d-work', 'd-draft', 'd-old-note']))
  })

  it('holds the originals of pictures written as WebP beside what was deleted (v0.260)', async () => {
    backend.answer('held_originals', () => [
      {
        id: 'o-still',
        path: 'C:/Channels/Dusk/Low Tide/raw/still 01.jpg',
        name: 'still 01.jpg',
        size: 3_200_000,
        webp: 'C:/Channels/Dusk/Low Tide/raw/still 01.webp',
        webp_size: 410_000,
        work_id: GONE,
        title: 'Low Tide',
        converted_at: NOW,
        restorable: true,
      },
    ])
    const { client } = renderApp('/trash')
    await settled(client)

    const row = await rowOf('still 01.jpg')
    expect(within(row).getByText(en.trash.entity.original)).toBeInTheDocument()
    expect(within(row).getByText('· from “Low Tide”')).toBeInTheDocument()
    fireEvent.click(
      screen.getByRole('button', { name: new RegExp(`^${en.trash.entity.original}`) }),
    )
    const main = await screen.findByRole('main')
    await vi.waitFor(() => expect(within(main).queryByText('Third pass')).toBeNull())

    fireEvent.click(within(row).getByRole('button', { name: en.trash.restore }))
    await settled(client)
    expect(backend.argsOf('restore_original')).toEqual([{ id: 'o-still' }])
    expect(backend.argsOf('restore_deletion')).toEqual([])

    // Deleted for good, it says the file leaves the disk and the WebP stays.
    fireEvent.click(within(row).getByRole('button', { name: /^More for/ }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.trash.purge }))
    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent(en.trash.purgeOriginalBody)
  })
})
