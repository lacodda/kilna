import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { ScheduledRelease, ScoredWork } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The catalogue as covers (v0.235): one list with the table's - the same
 * order, funnels and ticks - drawn by its pictures. Walked the way covers are
 * gone over: which carry the mark, which changed this month, and from one to
 * the next.
 */

const say = (text: string, values: Record<string, string | number>) =>
  Object.entries(values).reduce(
    (out, [key, value]) => out.replace(`{{${key}}}`, String(value)),
    text,
  )

let backend: Backend
/** The rows the studio answers with, the covers' days written on them. */
let days: Record<string, string>

beforeEach(() => {
  sessionStorage.clear()
  localStorage.setItem('kilna.catalogue.look', 'gallery')
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  days = {}
  const answers = answersFor(studio())
  const rows = answers.catalogue as () => ScoredWork[]
  backend = mockBackend({
    ...answers,
    catalogue: () =>
      rows().map((row) =>
        days[row.work_id] === undefined ? row : { ...row, cover_at: days[row.work_id] },
      ),
  })
})

afterEach(() => {
  localStorage.removeItem('kilna.catalogue.look')
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open() {
  const { client } = renderApp('/catalogue')
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findAllByRole('listitem')
  await settled(client)
  return { client, main }
}

/** The titles of the tiles, in their order. */
const tiles = (main: HTMLElement) =>
  within(main)
    .getAllByRole('listitem')
    .map((tile) => tile.dataset.workId)

const funnel = async (main: HTMLElement, column: string) => {
  await act(async () => {
    fireEvent.click(
      within(main).getByRole('button', { name: say(en.catalogue.filterColumn, { column }) }),
    )
  })
  return screen.findByRole('dialog')
}

describe('the catalogue as covers', () => {
  it('is the list the table shows, and the table again by the switch', async () => {
    const { main } = await open()
    const shown = tiles(main)
    expect(within(main).queryByRole('table')).toBeNull()

    await act(async () => {
      fireEvent.click(within(main).getByRole('radio', { name: en.catalogue.look.table }))
    })
    const rows = [
      ...within(main).getByRole('table').querySelectorAll<HTMLElement>('[data-work-id]'),
    ]
    expect(rows.map((row) => row.dataset.workId)).toEqual(shown)
    expect(localStorage.getItem('kilna.catalogue.look')).toBe('table')
  })

  it('opens a work at its cover by the picture', async () => {
    const { main } = await open()
    const tile = within(main)
      .getAllByRole('listitem')
      .find((one) => one.dataset.workId === IDS.audio)!
    await act(async () => {
      fireEvent.click(
        within(tile)
          .getAllByRole('button')
          .find((one) => one.hasAttribute('data-grab'))!,
      )
    })
    expect(await screen.findByRole('region', { name: en.cover.idea.title })).toBeInTheDocument()
  })

  it('says when a cover changed, and narrows to the month it changed in', async () => {
    days[IDS.audio] = NOW
    const { main } = await open()
    const all = tiles(main).length

    const popup = await funnel(main, en.catalogue.column.cover)
    const none = within(popup).getByRole('checkbox', {
      name: say(en.catalogue.tickCount, { label: en.catalogue.noCover, count: all - 1 }),
    })
    expect(none).toBeInTheDocument()
    const month = within(popup)
      .getAllByRole('checkbox')
      .find((one) => one !== none)!
    await act(async () => fireEvent.click(month))

    await waitFor(() => expect(tiles(main)).toEqual([IDS.audio]))
  })

  it('ticks from a tile, and the bar reaches what was ticked', async () => {
    const { main } = await open()
    const tile = within(main).getAllByRole('listitem')[0]!
    await act(async () => fireEvent.click(within(tile).getByRole('checkbox')))
    await act(async () =>
      fireEvent.click(within(main).getByRole('button', { name: en.catalogue.action.delete })),
    )
    await waitFor(() =>
      expect(backend.argsOf('delete_works')).toEqual([{ ids: [tile.dataset.workId] }]),
    )
  })
})

describe('when a work went out', () => {
  it('is asked of the line, by the month, and said in a column', async () => {
    const releases = answersFor(studio()).calendar as () => ScheduledRelease[]
    backend.answer('calendar', () =>
      releases().map((release, at) =>
        at === 0
          ? { ...release, work_id: IDS.audio, status: 'released', released_at: '2024-03-15' }
          : { ...release, status: 'planned', released_at: null },
      ),
    )
    const { client, main } = await open()
    const box = within(main).getByRole('textbox', { name: en.works.search })
    await act(async () => fireEvent.change(box, { target: { value: 'released:03.2024' } }))
    await settled(client)

    // The song speaks through what was made from it: its audio went out.
    expect(tiles(main)).toContain(IDS.audio)
    expect(tiles(main).length).toBeLessThan(4)

    await act(async () => fireEvent.change(box, { target: { value: 'released:2024-04' } }))
    await settled(client)
    expect(within(main).queryAllByRole('listitem')).toEqual([])
    expect(within(main).getByText(en.empty.worksFiltered)).toBeInTheDocument()
  })
})
