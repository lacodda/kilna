import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Find, Plugin, PluginCommand, PluginFound } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

const dialog = vi.hoisted(() => ({
  open: vi.fn<(options: unknown) => Promise<unknown>>(),
  save: vi.fn<(options: unknown) => Promise<unknown>>(),
}))
vi.mock('@tauri-apps/plugin-dialog', () => dialog)

/*
 * Bringing in and taking out through a plugin (v1.40, ADR 0217): the plugin
 * only says what it found, the rows are shown with whose each is, one that is
 * not certain is asked about, and what is left ticked is brought in on one
 * press.
 */

const command = (key: string, over: Partial<PluginCommand>): PluginCommand => ({
  key,
  label: key,
  labels: {},
  description: null,
  descriptions: {},
  target: 'import',
  ...over,
})

const READER: Plugin = {
  executable: 'kilna-plugin-table',
  path: 'C:/workspace/plugins/kilna-plugin-table.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: {},
  manifest: {
    protocol_version: 1,
    name: 'table',
    version: '0.1.0',
    description: null,
    descriptions: {},
    commands: [
      command('table', {
        label: 'Channel table',
        description: 'a .csv of numbers',
        place: { type: 'file', extensions: ['csv'] },
      }),
      command('library', { label: 'The library' }),
      command('sheet', {
        label: 'A sheet of the works',
        target: 'export',
        place: { type: 'file', extensions: ['csv'] },
      }),
    ],
    settings: [],
  },
}

const row = (title: string, over: Partial<PluginFound> = {}): PluginFound => ({
  title,
  url: null,
  date: null,
  note: null,
  numbers: { views: 1204, avg_view_pct: 41 },
  kind: null,
  text: null,
  tags: [],
  meta: {},
  ...over,
})

const FOUND = [
  row('The night ferry'),
  row('Lighthouse (live)'),
  row('Sand and salt', { kind: 'song' }),
  row('Still water'),
]

const FINDS: Find[] = [
  {
    found: FOUND[0]!,
    standing: 'numbers',
    work: { id: 'w-ferry', title: 'The night ferry', kind: 'song', day: '2026-11-02' },
    offered: [],
    since: null,
    placeless: false,
  },
  {
    found: FOUND[1]!,
    standing: 'choose',
    work: null,
    offered: [
      { id: 'w-light', title: 'Lighthouse', kind: 'video', day: '2026-11-02' },
      { id: 'w-fog', title: 'Lighthouse and fog', kind: 'song', day: null },
    ],
    since: null,
    placeless: false,
  },
  {
    found: FOUND[2]!,
    standing: 'new',
    work: null,
    offered: [],
    since: null,
    placeless: false,
  },
  {
    found: FOUND[3]!,
    standing: 'here',
    work: { id: 'w-still', title: 'Still water', kind: 'song', day: null },
    offered: [],
    since: '2026-12-20',
    placeless: false,
  },
]

let workspace: Studio
let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  dialog.open.mockReset().mockResolvedValue('C:/Downloads/Table data.csv')
  dialog.save.mockReset().mockResolvedValue('C:/Downloads/works.csv')
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    list_plugins: () => [READER],
    read_through_plugin: () => ({ found: FOUND, left: [], message: null }),
    survey_finds: ({ kind }) => ({ kind: kind ?? 'video', finds: FINDS }),
    bring_finds: () => ({ numbers: 2, works: ['w-new'], passed: 0, refused: [] }),
    write_through_plugin: () => ({ files: ['C:/Downloads/works.csv'], message: null }),
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function openData() {
  const view = renderApp('/settings/data')
  await settled(view.client)
  return view
}

const box = (name: string) => screen.getByRole('checkbox', { name })

describe('bringing in through a plugin', () => {
  it('shows whose each row is, asks about the unclear one and brings in what is ticked', async () => {
    const shown = vi.spyOn(Element.prototype, 'scrollIntoView')
    const view = await openData()
    fireEvent.click(await screen.findByRole('button', { name: /Channel table/ }))

    expect(await screen.findByText('4 rows found')).toBeVisible()
    expect(dialog.open).toHaveBeenCalledWith(
      expect.objectContaining({ filters: [{ name: 'Channel table', extensions: ['csv'] }] }),
    )
    expect(backend.argsOf('read_through_plugin')[0]).toMatchObject({
      executable: 'kilna-plugin-table',
      command: 'table',
      place: 'C:/Downloads/Table data.csv',
    })

    // What comes is ticked; what is here, and what is not certain, cannot be.
    expect(box('The night ferry')).toBeChecked()
    expect(box('Sand and salt')).toBeChecked()
    expect(box('Still water')).toHaveAttribute('aria-disabled', 'true')
    expect(box('Lighthouse (live)')).not.toBeChecked()
    expect(screen.getByText('its name is like “Lighthouse” and “Lighthouse and fog”')).toBeVisible()
    // Its row names its kind, so none is asked for.
    expect(screen.queryByRole('combobox', { name: en.finds.kind })).toBeNull()

    // Narrowed to the one question, and answered.
    fireEvent.click(screen.getByRole('button', { name: 'Need an answer 1' }))
    expect(screen.queryByRole('checkbox', { name: 'The night ferry' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Whose row “Lighthouse (live)” is' }))
    fireEvent.click(await screen.findByRole('menuitem', { name: /^Lighthouse\s*Video · Nov 2$/ }))
    await waitFor(() => expect(box('Lighthouse (live)')).toBeChecked())
    // Nothing is left to ask, so the list is whole again.
    expect(box('The night ferry')).toBeChecked()

    fireEvent.click(box('The night ferry'))
    expect(screen.getByText('Chosen 2: numbers for 1 work, 1 new work')).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: 'Bring in 2' }))

    await waitFor(() => expect(backend.argsOf('bring_finds')).toHaveLength(1))
    expect(backend.argsOf('bring_finds')[0]).toMatchObject({
      executable: 'kilna-plugin-table',
      chosen: [
        { found: { title: 'Lighthouse (live)' }, work_id: 'w-light' },
        { found: { title: 'Sand and salt' }, work_id: null },
      ],
    })
    expect(await screen.findByText('Numbers kept for 2 works. 1 new work.')).toBeVisible()
    await settled(view.client)
    expect(screen.queryByText('4 rows found')).toBeNull()
    // The list folded away under the window: the section is brought back.
    expect(shown.mock.contexts.at(-1)).toBe(
      screen.getByRole('heading', { name: en.finds.title }).parentElement,
    )
  })

  it('takes the kind kilna reads off the rows until another is said', async () => {
    backend.answer('survey_finds', ({ kind }) => ({
      kind: kind ?? 'video',
      finds: [
        { ...FINDS[2]!, found: row('Sand and salt') },
        {
          ...FINDS[1]!,
          offered: [
            { id: 'w-1', title: 'Lighthouse', kind: 'song', day: '2026-11-02' },
            { id: 'w-2', title: 'Lighthouse', kind: 'song', day: null },
          ],
        },
      ],
    }))
    await openData()
    fireEvent.click(await screen.findByRole('button', { name: 'The library' }))
    const kinds = await screen.findByRole('combobox', { name: en.finds.kind })
    expect(kinds).toHaveTextContent('Video')
    // Two of one name say which each is.
    expect(
      screen.getByText('its name is like “Lighthouse” (Song · Nov 2) and “Lighthouse” (Song)'),
    ).toBeVisible()

    fireEvent.click(screen.getByRole('button', { name: 'Bring in 1' }))
    await waitFor(() => expect(backend.argsOf('bring_finds')).toHaveLength(1))
    expect(backend.argsOf('bring_finds')[0]).toMatchObject({ kind: 'video' })
  })

  it('reads a service without asking for a file, and does nothing when none is chosen', async () => {
    await openData()
    fireEvent.click(await screen.findByRole('button', { name: 'The library' }))
    await waitFor(() => expect(backend.argsOf('read_through_plugin')).toHaveLength(1))
    expect(dialog.open).not.toHaveBeenCalled()
    expect(backend.argsOf('read_through_plugin')[0]).toMatchObject({ place: null })

    await screen.findByText('4 rows found')
    dialog.open.mockResolvedValue(null)
    fireEvent.click(screen.getByRole('button', { name: /Channel table/ }))
    await waitFor(() => expect(dialog.open).toHaveBeenCalled())
    expect(backend.argsOf('read_through_plugin')).toHaveLength(1)
  })

  it('draws neither heading while no plugin offers anything', async () => {
    backend.answer('list_plugins', () => [{ ...READER, enabled: false }])
    await openData()
    const main = screen.getByRole('main')
    expect(within(main).getByText(en.data.groupIn)).toBeVisible()
    expect(within(main).queryByText(en.finds.title)).toBeNull()
    expect(within(main).queryByText(en.finds.out)).toBeNull()
  })
})

describe('taking out through a plugin', () => {
  it('hands the works over to be written where the person says', async () => {
    await openData()
    fireEvent.click(await screen.findByRole('button', { name: 'A sheet of the works' }))
    await waitFor(() => expect(backend.argsOf('write_through_plugin')).toHaveLength(1))
    expect(backend.argsOf('write_through_plugin')[0]).toMatchObject({
      command: 'sheet',
      place: 'C:/Downloads/works.csv',
    })
    expect(await screen.findByText('A sheet of the works: done.')).toBeVisible()
  })
})
