import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { PlaylistPatch, PlaylistView, ReleaseFieldValue } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, listed, NOW, playlist, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The playlists (v0.251, ADR 0146): the list under its topics, an open one
 * with its releases in order, and a release's card, where the same writes are
 * made. Each is held to the one write it should make, against the mocked
 * backend - which keeps what it is told, as the real one does.
 */

let backend: Backend
let workspace: Studio

const night = () => workspace.playlists.find((one) => one.id === IDS.playlist)!

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    update_playlist: ({ id, patch }) => {
      const found = workspace.playlists.find((one) => one.id === id)!
      return Object.assign(found, patch as PlaylistPatch)
    },
    move_playlist: () => null,
    move_in_playlist: () => null,
    remove_from_playlist: ({ playlistId, releaseIds }) => {
      const found = workspace.playlists.find((one) => one.id === playlistId)!
      const gone = new Set(releaseIds as string[])
      found.items = found.items.filter((item) => !gone.has(item.release_id))
      return gone.size
    },
    add_to_playlist: ({ playlistId, releaseIds }) => {
      const found = workspace.playlists.find((one) => one.id === playlistId)!
      const asked = new Set(releaseIds as string[])
      const rows = workspace.releases.filter((row) => asked.has(row.id))
      found.items = [...found.items, ...rows.map((row) => listed(workspace.works, row))]
      return asked.size
    },
  })
})

afterEach(() => vi.useRealTimers())

async function opened(path: string) {
  const { client } = renderApp(path)
  const main = await screen.findByRole('main')
  await settled(client)
  return { client, main }
}

describe('the list of playlists', () => {
  it('reads by topic, each with what it holds, the ones set aside folded', async () => {
    workspace.playlists.push(playlist({ id: 'pl-old', title: 'Old Days', aside: true }))
    const { client, main } = await opened('/playlists')

    const mood = within(main).getByRole('list', { name: 'By mood' })
    expect(within(mood).getByRole('listitem')).toHaveTextContent(/Night Roads.*2/)
    expect(within(main).getByRole('list', { name: 'By use' })).toHaveTextContent('Deep Work')
    expect(within(main).queryByText('Old Days')).toBeNull()

    fireEvent.click(within(main).getByRole('button', { name: 'Set aside: 1' }))
    await settled(client)
    expect(within(main).getByText('Old Days')).toBeInTheDocument()
  })

  it('asks one playlist of a topic for each release, and says it does', async () => {
    const { client, main } = await opened('/playlists')
    expect(within(main).queryByText(en.playlists.oneEach)).toBeNull()
    fireEvent.click(within(main).getByRole('button', { name: 'Topic By mood: actions' }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.playlists.askOne }))
    await settled(client)
    expect(backend.argsOf('update_playlist')).toEqual([
      { id: IDS.playlist, patch: { one_of_topic: true } },
    ])
    expect(within(main).getByText(en.playlists.oneEach)).toBeInTheDocument()
  })

  it('finds one by what goes in it, one set aside among them', async () => {
    workspace.playlists.push(
      playlist({ id: 'pl-old', title: 'Old Days', rule: 'Before dark.', aside: true }),
    )
    const { main } = await opened('/playlists')

    fireEvent.change(within(main).getByRole('textbox', { name: en.playlists.search }), {
      target: { value: 'dark' },
    })
    expect(within(main).getByText('Night Roads')).toBeInTheDocument()
    expect(within(main).getByText('Old Days')).toBeInTheDocument()
    expect(within(main).queryByText('Deep Work')).toBeNull()
  })

  it('moves one within its topic, as a place in the whole order', async () => {
    workspace.playlists.push(
      playlist({ id: 'pl-rain', title: 'Rain, Wind & Snow', topic: 'By mood', position: 2 }),
    )
    const { client, main } = await opened('/playlists')

    const mood = within(main).getByRole('list', { name: 'By mood' })
    const [first] = within(mood).getAllByRole('listitem')
    fireEvent.keyDown(first!, { key: 'ArrowDown', altKey: true })
    await settled(client)

    // After the other of its topic, which stands last of three.
    expect(backend.argsOf('move_playlist')).toEqual([{ id: IDS.playlist, index: 2 }])
  })

  it('opens the one just made', async () => {
    backend.answer('create_playlist', ({ playlist: made }) => {
      const row = playlist({ id: 'pl-new', ...(made as { title: string }) })
      workspace.playlists.push(row)
      return row
    })
    const { client, main } = await opened('/playlists')

    fireEvent.click(within(main).getByRole('button', { name: en.playlists.new }))
    const dialog = await screen.findByRole('dialog')
    fireEvent.change(within(dialog).getByRole('textbox', { name: en.playlists.name }), {
      target: { value: ' First Light ' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: en.playlists.make }))
    await settled(client)

    expect(backend.argsOf('create_playlist')).toEqual([
      { playlist: { title: 'First Light', kind: 'theme' } },
    ])
    expect(await within(main).findByRole('textbox', { name: en.playlists.name })).toHaveValue(
      'First Light',
    )
  })
})

describe('an open playlist', () => {
  it('is put in order only by hand', async () => {
    const { client, main } = await opened(`/playlists/${IDS.playlist}`)
    const row = () => within(main).getByRole('listitem', { name: 'Paper Lanterns (clip)' })

    fireEvent.keyDown(row(), { key: 'ArrowUp', altKey: true })
    await settled(client)
    expect(backend.argsOf('move_in_playlist')).toEqual([])

    fireEvent.click(within(main).getByRole('radio', { name: en.playlists.orders.hand }))
    await settled(client)
    expect(backend.argsOf('update_playlist')).toEqual([
      { id: IDS.playlist, patch: { ordering: 'hand' } },
    ])
    fireEvent.keyDown(row(), { key: 'ArrowUp', altKey: true })
    await settled(client)
    expect(backend.argsOf('move_in_playlist')).toEqual([
      { playlistId: IDS.playlist, releaseId: IDS.youtube, index: 0 },
    ])
  })

  it('keeps a season once both of its ends are said', async () => {
    night().kind = 'season'
    const { client, main } = await opened(`/playlists/${IDS.playlist}`)
    const choose = async (name: string, option: string) => {
      fireEvent.click(within(main).getByRole('combobox', { name }))
      const row = await screen.findByRole('option', { name: option })
      // A press and a release: the list answers the pointer, not the click alone.
      fireEvent.pointerDown(row, { pointerType: 'mouse' })
      fireEvent.click(row)
      await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
      await settled(client)
    }

    await choose(en.playlists.seasonDay.from, '31')
    await choose(en.playlists.seasonMonth.from, 'Dec')
    await choose(en.playlists.seasonDay.to, '31')
    expect(backend.argsOf('update_playlist')).toEqual([])
    await choose(en.playlists.seasonMonth.to, 'Feb')

    // The 31st of a month that has none is its last day.
    expect(backend.argsOf('update_playlist')).toEqual([
      { id: IDS.playlist, patch: { season: { from: '12-31', to: '02-29' } } },
    ])
  })

  it('is filled with what is ticked, the oldest first', async () => {
    const { client, main } = await opened(`/playlists/${IDS.playlistEmpty}`)
    fireEvent.click(within(main).getByRole('button', { name: en.playlists.addReleases }))
    const dialog = await screen.findByRole('dialog')
    await settled(client)

    fireEvent.click(within(dialog).getByRole('checkbox', { name: /Paper Lanterns — audio/ }))
    fireEvent.click(within(dialog).getByRole('checkbox', { name: /Paper Lanterns \(clip\)/ }))
    fireEvent.click(within(dialog).getByRole('button', { name: 'Add 2' }))
    await settled(client)

    expect(backend.argsOf('add_to_playlist')).toEqual([
      { playlistId: IDS.playlistEmpty, releaseIds: [IDS.youtube, IDS.audioRelease] },
    ])
  })

  it('of everything offers what it lacks', async () => {
    night().kind = 'everything'
    night().items = night().items.filter((item) => item.release_id !== IDS.youtube)
    const { client, main } = await opened(`/playlists/${IDS.playlist}`)

    fireEvent.click(await within(main).findByRole('button', { name: 'Add the 1 it lacks' }))
    await settled(client)
    expect(backend.argsOf('add_to_playlist')).toEqual([
      { playlistId: IDS.playlist, releaseIds: [IDS.youtube] },
    ])
  })
})

describe('what is wrong with a playlist', () => {
  it('is said over its releases, and the closed ones go out of it in one press', async () => {
    const closed = { state: 'private' as const, since: '2026-09-01' }
    night().items = night().items.map((item) =>
      item.release_id === IDS.youtube
        ? { ...item, status: 'released' as const, availability: closed }
        : { ...item, status: 'released' as const, availability: null },
    )
    // Read off what is in it at each asking, as the backend does.
    Object.defineProperty(night(), 'checks', {
      enumerable: true,
      get(this: PlaylistView): PlaylistView['checks'] {
        const items = this.items.filter((item) => item.availability !== null)
        return items.length === 0
          ? []
          : [{ kind: 'closed', items, left: this.items.length - items.length }]
      },
    })
    const { client, main } = await opened(`/playlists/${IDS.playlist}`)

    const said = within(main).getByRole('list', { name: en.playlists.checks.title })
    expect(said).toHaveTextContent('1 release in it can no longer be opened; left to watch: 1')
    // The same on its row of the list.
    const mood = within(main).getByRole('list', { name: 'By mood' })
    expect(mood).toHaveTextContent(/can no longer be opened/)

    fireEvent.click(within(said).getByRole('button', { name: 'Take 1 out' }))
    await settled(client)
    expect(backend.argsOf('remove_from_playlist')).toEqual([
      { playlistId: IDS.playlist, releaseIds: [IDS.youtube] },
    ])
    expect(within(main).queryByRole('list', { name: en.playlists.checks.title })).toBeNull()
  })
})

describe('the releases in no playlist by theme', () => {
  // Both of the fixture's releases, each with its day.
  const loose = () => {
    night().items = []
    workspace.releases.find((row) => row.id === IDS.youtube)!.scheduled_at = '2026-09-20'
  }

  it('are put in one from the list, and stay in it until it is left', async () => {
    loose()
    const { client, main } = await opened('/playlists')
    fireEvent.click(within(main).getByRole('button', { name: /^Unsorted/ }))
    await settled(client)

    const put = await within(main).findByRole('button', {
      name: 'Put “Paper Lanterns (clip)” in playlists',
    })
    fireEvent.click(put)
    const menu = await screen.findByRole('menu')
    fireEvent.click(within(menu).getByRole('menuitemcheckbox', { name: /Deep Work/ }))
    await settled(client)
    expect(backend.argsOf('add_to_playlist')).toEqual([
      { playlistId: IDS.playlistEmpty, releaseIds: [IDS.youtube] },
    ])
    // Where it stood, with the playlist's name on it and the way out of it.
    expect(
      within(main).getByRole('button', { name: 'Take out of “Deep Work”', hidden: true }),
    ).toBeInTheDocument()
    // The count is of what is left to sort.
    const entry = within(main).getByRole('button', { name: /^Unsorted/, hidden: true })
    expect(entry).toHaveTextContent(/1$/)
  })

  it('go in together, the ticked of them', async () => {
    loose()
    const { client, main } = await opened('/playlists/unsorted')

    fireEvent.click(await within(main).findByRole('checkbox', { name: en.playlists.tickAll }))
    const bar = within(main).getByRole('toolbar', { name: en.playlists.sortTicked })
    fireEvent.click(within(bar).getByRole('button', { name: en.playlists.putIn }))
    const menu = await screen.findByRole('menu')
    fireEvent.click(within(menu).getByRole('menuitemcheckbox', { name: /Night Roads/ }))
    await settled(client)
    const [asked] = backend.argsOf('add_to_playlist') as { releaseIds: string[] }[]
    expect(new Set(asked!.releaseIds)).toEqual(new Set([IDS.youtube, IDS.audioRelease]))
  })

  it('say which topic asks for one of its playlists', async () => {
    const [row] = workspace.releases
    backend.answer('list_unsorted_releases', () => [
      { ...listed(workspace.works, row!), missing: ['Region'], twice: ['Sound'] },
    ])
    const { main } = await opened('/playlists/unsorted')
    expect(within(main).getByText('none in Region')).toBeInTheDocument()
    expect(within(main).getByText('several in Sound')).toBeInTheDocument()
  })

  it('are no row of the list when every release is sorted', async () => {
    const { main } = await opened('/playlists')
    expect(within(main).queryByRole('button', { name: /^Unsorted/ })).toBeNull()
  })
})

describe('the playlists on a release’s card', () => {
  const FIELD: ReleaseFieldValue = {
    key: 'playlists',
    label: 'Playlists',
    type: 'playlists',
    value: 'Night Roads',
    has_template: false,
  }

  it('are taken off and ticked, each kept as it is made', async () => {
    backend.answer('release_fields', () => [FIELD])
    const { client, main } = await opened(`/works/${IDS.video}`)

    fireEvent.click(await within(main).findByRole('button', { name: 'Playlists: choose' }))
    const menu = await screen.findByRole('menu')
    expect(within(menu).getByRole('menuitemcheckbox', { name: /Night Roads/ })).toBeChecked()
    fireEvent.click(within(menu).getByRole('menuitemcheckbox', { name: /Deep Work/ }))
    await settled(client)
    expect(backend.argsOf('add_to_playlist')).toEqual([
      { playlistId: IDS.playlistEmpty, releaseIds: [IDS.youtube] },
    ])

    fireEvent.keyDown(menu, { key: 'Escape' })
    fireEvent.click(
      within(main).getByRole('button', { name: 'Take out of “Night Roads”', hidden: true }),
    )
    await settled(client)
    expect(backend.argsOf('remove_from_playlist')).toEqual([
      { playlistId: IDS.playlist, releaseIds: [IDS.youtube] },
    ])
  })

  // Nothing to answer the field with: it is no gap in what the release says.
  it('are no gap in a space that keeps none', async () => {
    workspace.playlists.length = 0
    backend.answer('release_fields', () => [
      { ...FIELD, value: '' },
      { key: 'title', label: 'Title', type: 'line', value: 'Lanterns', has_template: false },
    ])
    const { main } = await opened(`/works/${IDS.video}`)
    expect(await within(main).findByText(en.releases.meta.complete)).toBeInTheDocument()
  })
})
