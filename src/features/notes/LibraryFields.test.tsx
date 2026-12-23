import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Note } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * An entry of the library on the Notes screen (ADR 0066): two about one work
 * of culture are made one from here (v0.244).
 */

let backend: Backend
let entries: Note[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  const entry = (id: string, title: string, author: string): Note => ({
    ...workspace.notes[0]!,
    id,
    kind: 'source',
    work_id: null,
    title,
    attribution: author,
    year: null,
    medium: 'film',
    body: '',
    tags: [],
    aliases: [],
  })
  entries = [
    entry('e-joy', 'Old Joy', 'Kelly Reichardt'),
    entry('e-radost', 'Старая радость', 'Келли Райхардт'),
    entry('e-cow', 'First Cow', 'Kelly Reichardt'),
  ]
  backend = mockBackend({
    ...answersFor(workspace),
    list_notes: () => entries,
    entry_worked_in: () => [],
    merge_entries: ({ intoId }) => entries.find((one) => one.id === intoId),
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('the library as a table (v1.36)', () => {
  it('reads by author, sorts by any column with the unsaid last, and opens an entry', async () => {
    entries[0]!.year = '2006'
    entries[2]!.year = '2019'
    entries[2]!.medium = 'book'
    const { client } = renderApp('/notes?kind=source')
    await settled(client)
    const table = await screen.findByRole('table')
    const titles = () =>
      within(table)
        .getAllByRole('row')
        .slice(1)
        .map((row) => within(row).getAllByRole('cell')[0]!.textContent)
    expect(titles()).toEqual(['First Cow', 'Old Joy', 'Старая радость'])

    fireEvent.click(within(table).getByRole('button', { name: en.library.year }))
    expect(titles()).toEqual(['Old Joy', 'First Cow', 'Старая радость'])
    fireEvent.click(within(table).getByRole('button', { name: en.library.year }))
    expect(titles()).toEqual(['First Cow', 'Old Joy', 'Старая радость'])

    fireEvent.click(within(table).getByRole('button', { name: 'Old Joy' }))
    expect(await screen.findByRole('button', { name: en.library.merge })).toBeInTheDocument()
  })
})

describe('an entry of the library', () => {
  it('is merged into the one picked, which opens in its place', async () => {
    const { client } = renderApp('/notes/e-joy?kind=source')
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: en.library.merge }))
    const dialog = await screen.findByRole('dialog')
    const rows = await within(dialog).findAllByRole('listitem')
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringContaining('First Cow'),
      expect.stringContaining('Старая радость'),
    ])
    expect(within(dialog).getByRole('button', { name: en.library.mergePick })).toBeDisabled()

    fireEvent.change(within(dialog).getByRole('textbox', { name: en.library.search }), {
      target: { value: 'радость' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: /Старая радость/ }))
    fireEvent.click(
      within(dialog).getByRole('button', { name: 'Merge into Келли Райхардт, «Старая радость»' }),
    )
    await waitFor(() =>
      expect(backend.argsOf('merge_entries')).toEqual([{ id: 'e-joy', intoId: 'e-radost' }]),
    )
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(await screen.findByDisplayValue('Старая радость')).toBeInTheDocument()
  })
})
