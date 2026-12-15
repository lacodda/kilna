import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { BulkOutcome, CollectionPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The collections, through every door that changes what one holds: the
 * collection's own page, the catalogue's bar, a row carried onto the shelf,
 * and a work's header. Each is held to the one write it should make - the
 * whole order, or the works to add - against the mocked backend.
 */

const added: BulkOutcome = { changed: 1, skipped: [] }
let backend: Backend
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  // Two works in the album, so it has an order to change.
  const harbour = workspace.works.find((work) => work.id === IDS.draft)!
  harbour.collection_id = IDS.collection
  workspace.collections[0]!.work_ids = [IDS.song, IDS.draft]
  backend = mockBackend({
    ...answersFor(workspace),
    set_collection_contents: () => null,
    add_to_collection: () => added,
  })
})

afterEach(() => {
  vi.useRealTimers()
  Reflect.deleteProperty(document, 'elementFromPoint')
})

describe('the collections screen', () => {
  it('draws each collection with how full it is against its goal', async () => {
    const { client } = renderApp('/collections')
    const main = await screen.findByRole('main')
    const card = (await within(main).findByText('Riverside')).closest('button')!
    await settled(client)

    expect(within(card).getByText('2 of 8')).toBeInTheDocument()
    expect(within(card).getByText('6 to go')).toBeInTheDocument()
  })

  it('puts the works in order from the keyboard, as one write of the whole list', async () => {
    const { client } = renderApp(`/collections/${IDS.collection}`)
    const row = await screen.findByRole('listitem', { name: 'Harbour Lights' })
    await settled(client)

    fireEvent.keyDown(row, { key: 'ArrowUp', altKey: true })
    await settled(client)

    expect(backend.argsOf('set_collection_contents')).toEqual([
      { id: IDS.collection, workIds: [IDS.draft, IDS.song] },
    ])
  })

  it('fills the works in as a table, a field a column, a cell kept on leaving it', async () => {
    backend.answer('update_work', ({ id }) => studio().works.find((work) => work.id === id))
    const { client } = renderApp(`/collections/${IDS.collection}`)
    await screen.findByRole('listitem', { name: 'Harbour Lights' })
    await settled(client)

    fireEvent.click(screen.getByRole('radio', { name: en.collections.viewTable }))
    await settled(client)
    const key = await screen.findByRole('textbox', { name: 'Key · Paper Lanterns' })
    expect(key).toHaveValue('A minor')
    fireEvent.change(key, { target: { value: 'D minor' } })
    fireEvent.blur(key)
    await settled(client)

    expect(backend.argsOf('update_work')).toEqual([
      { id: IDS.song, patch: { meta: { key: 'D minor' } } },
    ])
  })

  it('keeps its buttons to one row, the rarer ones under More (v0.199)', async () => {
    const { client } = renderApp(`/collections/${IDS.collection}`)
    await screen.findByRole('listitem', { name: 'Harbour Lights' })
    await settled(client)
    const main = screen.getByRole('main')

    // The quota check, the matcher and the studio's pack are one press
    // further, and still all there.
    expect(within(main).queryByRole('button', { name: en.quota.checkCollection })).toBeNull()
    fireEvent.click(within(main).getByRole('button', { name: en.collections.more }))
    const menu = await screen.findByRole('menu')
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((item) => item.textContent),
    ).toEqual([en.quota.checkCollection, en.matcher.open, en.studio.open])
  })

  it('takes a work out by writing the list without it', async () => {
    const { client } = renderApp(`/collections/${IDS.collection}`)
    const out = await screen.findByRole('button', {
      name: en.collections.takeOutWork.replace('{{title}}', 'Paper Lanterns'),
    })
    await settled(client)

    fireEvent.click(out)
    await settled(client)

    expect(backend.argsOf('set_collection_contents')).toEqual([
      { id: IDS.collection, workIds: [IDS.draft] },
    ])
  })
})

describe('what a collection of its kind keeps', () => {
  it('writes each field alone, a month only as a month', async () => {
    const album = workspace.collections[0]!
    workspace.profile.config.collection_kinds.find((kind) => kind.key === album.kind)!.fields = [
      { key: 'month', label: 'Month', type: 'month' },
      { key: 'cross_checked', label: 'Held against the neighbours', type: 'boolean' },
      { key: 'arc', label: 'Arc of the month', type: 'multiline' },
    ]
    album.meta = { month: '2026-10' }
    backend.answer('update_collection', ({ patch }) => {
      album.meta = { ...album.meta, ...(patch as CollectionPatch).meta }
      return album
    })
    const { client } = renderApp(`/collections/${IDS.collection}`)
    const fields = await screen.findByRole('region', { name: en.collections.fields })
    await settled(client)

    const month = within(fields).getByRole('textbox', { name: 'Month' })
    expect(month).toHaveValue('2026-10')
    fireEvent.focus(month)
    fireEvent.change(month, { target: { value: 'soon' } })
    fireEvent.blur(month)
    expect(month).toHaveValue('2026-10')
    fireEvent.focus(month)
    fireEvent.change(month, { target: { value: '11.2026' } })
    fireEvent.blur(month)
    await settled(client)

    fireEvent.click(within(fields).getByRole('switch', { name: 'Held against the neighbours' }))
    await settled(client)
    const arc = within(fields).getByRole('textbox', { name: 'Arc of the month' })
    fireEvent.focus(arc)
    fireEvent.change(arc, { target: { value: 'From fog to first snow' } })
    fireEvent.blur(arc)
    await settled(client)

    expect(backend.argsOf('update_collection')).toEqual([
      { id: IDS.collection, patch: { meta: { month: '2026-11' } } },
      { id: IDS.collection, patch: { meta: { cross_checked: true } } },
      { id: IDS.collection, patch: { meta: { arc: 'From fog to first snow' } } },
    ])
  })

  it('draws no fields for a kind that keeps none', async () => {
    const { client } = renderApp(`/collections/${IDS.collection}`)
    await screen.findByRole('listitem', { name: 'Harbour Lights' })
    await settled(client)
    expect(screen.queryByRole('region', { name: en.collections.fields })).toBeNull()
  })

  it("offers the bank's items in the cell of the field they are bound to", async () => {
    const config = workspace.profile.config
    config.work_meta_fields.push({ key: 'tradition', label: 'Tradition', type: 'text' })
    config
      .note_kinds!.find((kind) => kind.key === 'channel')!
      .sections!.push({
        key: 'traditions',
        label: 'Traditions',
        shape: 'bank',
        binds: 'tradition',
      })
    backend.answer('bank_offers', () => [
      {
        fact_id: 'f-joik',
        name: 'Joik',
        group: null,
        attributes: [],
        state: 'available',
        until: null,
        claimed_by: null,
      },
    ])
    backend.answer('update_work', ({ id }) => studio().works.find((work) => work.id === id))
    const { client } = renderApp(`/collections/${IDS.collection}`)
    await screen.findByRole('listitem', { name: 'Harbour Lights' })
    await settled(client)
    fireEvent.click(screen.getByRole('radio', { name: en.collections.viewTable }))
    await settled(client)

    const cell = await screen.findByRole('combobox', { name: 'Tradition · Paper Lanterns' })
    expect(backend.argsOf('bank_offers')).toHaveLength(0)
    fireEvent.focus(cell)
    fireEvent.click(await screen.findByRole('option', { name: 'Joik' }))
    await settled(client)
    expect(backend.argsOf('bank_offers')[0]).toEqual({ workId: IDS.song, field: 'tradition' })
    expect(backend.argsOf('update_work')).toEqual([
      { id: IDS.song, patch: { meta: { tradition: 'Joik' } } },
    ])
  })
})

describe('putting works in a collection from the catalogue', () => {
  it('sends the ticked works to the collection chosen in the bar', async () => {
    const { client } = renderApp('/catalogue')
    const tick = await screen.findByRole('checkbox', {
      name: en.catalogue.select.replace('{{title}}', 'Paper Lanterns (clip)'),
    })
    await settled(client)

    fireEvent.click(tick)
    fireEvent.click(await screen.findByRole('button', { name: en.catalogue.bulk.toCollection }))
    fireEvent.click(await screen.findByRole('menuitemcheckbox', { name: /Riverside/ }))
    await settled(client)

    expect(backend.argsOf('add_to_collection')).toEqual([
      { id: IDS.collection, workIds: [IDS.video] },
    ])
  })

  it('takes a row carried onto a collection on the shelf', async () => {
    const { client, container } = renderApp('/catalogue')
    const main = await screen.findByRole('main')
    const title = await within(main).findByText('Paper Lanterns (clip)', { exact: true })
    await settled(client)

    fireEvent.pointerDown(title, { button: 0, clientX: 10, clientY: 10 })
    await act(async () => {
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 })
    })
    // The shelf stands while the row is in the air; jsdom lays nothing out,
    // so where the pointer is let go is said.
    const shelf = container.ownerDocument.querySelector(
      `[data-collection-drop="${IDS.collection}"]`,
    )
    expect(shelf, 'the shelf offers the collection').not.toBeNull()
    Object.defineProperty(document, 'elementFromPoint', { value: () => shelf, configurable: true })
    await act(async () => {
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 })
    })
    await settled(client)

    expect(backend.argsOf('add_to_collection')).toEqual([
      { id: IDS.collection, workIds: [IDS.video] },
    ])
  })
})

describe("a work's header", () => {
  it('puts the work in a collection from the chip that names none', async () => {
    const { client } = renderApp(`/works/${IDS.video}/overview`)
    const chip = await screen.findByRole('button', { name: new RegExp(en.collections.pickNone) })
    await settled(client)

    fireEvent.click(chip)
    fireEvent.click(await screen.findByRole('menuitemcheckbox', { name: /Riverside/ }))
    await settled(client)

    expect(backend.argsOf('add_to_collection')).toEqual([
      { id: IDS.collection, workIds: [IDS.video] },
    ])
  })
})
