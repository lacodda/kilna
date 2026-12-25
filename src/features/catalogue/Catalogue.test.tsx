import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, screen, within } from '@testing-library/react'
import type { RepeatMark, ScoredWork } from '@/lib/api/types'
import { say as sayLabel } from '@/lib/useProfile'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The catalogue as the mockup lays it out (v0.79): a toolbar of two rows with
 * no dropdown for the status or the tier, the table in a panel with the
 * columns a release is read by, and the bulk bar at the foot with its acts
 * named on buttons.
 *
 * The bar is the part worth walking. It used to be inserted above the table,
 * so ticking the first box moved every row down by the bar's height and the
 * next click landed a row lower than it was aimed; and moving a batch to
 * another status sat behind a menu called "Actions". Here a box is ticked,
 * the bar is found after the table rather than before it, and its buttons
 * reach the backend with exactly what was ticked.
 */

/** What the window hears of files held over it and dropped on it - by the
 *  one listener dowel's `windowDrop` puts up for every zone. */
type Dropped = (event: {
  payload: { type: string; paths?: string[]; position: { x: number; y: number } }
}) => void
let drop: Dropped = () => {}
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: (heard: Dropped) => {
      drop = heard
      return Promise.resolve(() => {})
    },
  }),
}))

let backend: Backend

beforeEach(() => {
  // The funnels live for the session: one test's ticks are not the next one's.
  sessionStorage.clear()
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  backend = mockBackend({
    ...answersFor(studio()),
    unschedule_works: ({ workIds }) => ({ changed: (workIds as string[]).length, skipped: 0 }),
    set_works_status: ({ workIds }) => ({ changed: (workIds as string[]).length, skipped: 0 }),
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** The catalogue, loaded, and the row a title stands on. */
async function open() {
  const { client } = renderApp('/catalogue')
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findByText('Harbour Lights', { exact: true })
  await settled(client)
  const rowOf = (title: string) => within(main).getByText(title, { exact: true }).closest('tr')!
  return { client, main, rowOf }
}

describe('the catalogue', () => {
  it('is the laboratory when held to the experiments, whatever clears its filters', async () => {
    const { client } = renderApp('/lab')
    await settled(client)
    const main = await screen.findByRole('main')
    await within(main).findByText('Breaks under guitars', { exact: true })
    expect(within(main).queryByText('Harbour Lights', { exact: true })).toBeNull()
    const box = within(main).getByRole('textbox', { name: en.works.search })
    fireEvent.change(box, { target: { value: 'harbour' } })
    await settled(client)
    expect(within(main).queryByText('Harbour Lights', { exact: true })).toBeNull()
    cleanup()
    // What the laboratory was narrowed by is not the catalogue's.
    await open()
  })

  it('narrows by status and tier without a dropdown for either', async () => {
    const { main } = await open()

    // The query box says `status:` and `tier:`, and the columns' funnels tick
    // them: a dropdown for each beside those was a third way to say one thing.
    expect(within(main).queryAllByRole('combobox')).toEqual([])
    expect(within(main).getByRole('textbox', { name: en.works.search })).toBeInTheDocument()

    // The words of a heading, as they are read out: the sort arrow beside
    // them is `aria-hidden`, and the cell's `aria-sort` says the direction.
    const headings = within(main)
      .getAllByRole('columnheader')
      .map((cell) => {
        const read = cell.cloneNode(true) as HTMLElement
        read.querySelectorAll('[aria-hidden]').forEach((mark) => mark.remove())
        return read.textContent
      })
    expect(headings).toEqual(
      expect.arrayContaining([
        en.catalogue.column.status,
        en.catalogue.column.release,
        en.catalogue.total,
      ]),
    )
  })

  it('shows a clip nobody judged the tier of its song, quietly (v1.37)', async () => {
    const shown = studio()
    const answers = answersFor(shown)
    const origin = { title: 'Paper Lanterns', kind: 'song', tier: 'picture' }
    backend = mockBackend({
      ...answers,
      catalogue: () =>
        (answers.catalogue as () => ScoredWork[])().map((row) =>
          row.title === 'Paper Lanterns (clip)' ? { ...row, total: null, tier: null, origin } : row,
        ),
    })
    const { rowOf } = await open()
    const word = sayLabel(
      shown.profile.config.work_kinds
        .find((kind) => kind.key === 'song')!
        .tiers.find((tier) => tier.key === 'picture')!.label,
    )

    const own = within(rowOf('Paper Lanterns')).getByLabelText(word)
    const lent = within(rowOf('Paper Lanterns (clip)')).getByLabelText(word)
    expect(lent).toHaveTextContent(own.textContent!)
    expect(lent.className).not.toBe(own.className)
    expect(lent.closest('td')).toHaveAttribute(
      'title',
      expect.stringContaining('“Paper Lanterns”') as string,
    )
  })

  it('drops the works carrying a mark when its funnel says without (v0.139)', async () => {
    const { main } = await open()
    await act(async () => {
      fireEvent.click(
        within(main).getByRole('button', {
          name: en.catalogue.filterColumn.replace('{{column}}', en.catalogue.column.marks),
        }),
      )
    })
    const popup = await screen.findByRole('dialog')
    await act(async () => {
      fireEvent.click(within(popup).getByRole('checkbox', { name: /^Working on it · \d+ of \d+$/ }))
    })
    expect(within(main).queryByText('Harbour Lights', { exact: true })).toBeNull()
    await act(async () => {
      fireEvent.click(within(popup).getByRole('radio', { name: en.catalogue.logic.exclude }))
    })
    expect(within(main).getByText('Harbour Lights', { exact: true })).toBeInTheDocument()
    expect(within(main).queryByText('Paper Lanterns', { exact: true })).toBeNull()
  })

  it('reads each work down to its next release and whether it can go out', async () => {
    const { rowOf } = await open()

    // The song is booked for the 22nd, and the studio's releases lack
    // nothing: a dot before the day says so (v0.140).
    const song = within(rowOf('Paper Lanterns'))
    expect(song.getByText('Sep 22')).toBeInTheDocument()
    expect(song.getByRole('img', { name: en.calendar.ready })).toBeInTheDocument()
    expect(song.getByText('Scored')).toBeInTheDocument()

    // Nothing booked: no date, and nothing to be ready.
    const draft = within(rowOf('Harbour Lights'))
    expect(draft.queryByRole('img', { name: en.calendar.ready })).toBeNull()
    expect(draft.getByText('Draft')).toBeInTheDocument()
  })

  it("draws a work's marks as their icons, each named by its mark", async () => {
    const { rowOf } = await open()

    // The words went to the tooltip and the name (v0.90.1): two marks took a
    // column as wide as a title.
    const song = within(rowOf('Paper Lanterns'))
    const marks = song.getByRole('group', { name: en.catalogue.column.marks })
    expect(within(marks).getByRole('img', { name: 'Working on it' })).toBeInTheDocument()
    expect(song.queryByText('Working on it')).toBeNull()
  })

  it("keeps a row's star at its end, apart from the tick and the title (v0.197)", async () => {
    backend.answer('update_work', ({ id }) => ({ id }))
    const { client, rowOf } = await open()
    const row = rowOf('Harbour Lights')
    const star = within(row).getByRole('button', { name: en.work.star })
    // The title's cell holds no star: a press that misses the title stays
    // in the cell that opens the work.
    const title = within(row).getByText('Harbour Lights', { exact: true }).closest('td')!
    expect(within(title).queryByRole('button', { name: en.work.star })).toBeNull()
    // It stands with the row's menu, at the end of the row.
    const menu = en.catalogue.rowMenu.replace('{{title}}', 'Harbour Lights')
    const end = within(row).getByRole('button', { name: menu }).closest('td')
    expect(star.closest('td')).toBe(end)
    // As large a target as the menu (v0.204): a star of 20 px four pixels from
    // it was a miss away from the menu.
    const sizeOf = (button: HTMLElement) => button.className.match(/\bsize-\d+\b/)?.[0]
    expect(sizeOf(star)).toBe(sizeOf(within(row).getByRole('button', { name: menu })))

    await act(async () => {
      fireEvent.click(star)
    })
    await settled(client)
    expect(backend.argsOf('update_work')).toEqual([{ id: IDS.draft, patch: { bookmarked: true } }])
  })

  it('raises a mark from its cell without opening the work (v0.139)', async () => {
    backend.answer('update_work', ({ id }) => ({ id }))
    const { client, main, rowOf } = await open()

    await act(async () => {
      fireEvent.click(
        within(rowOf('Harbour Lights')).getByRole('button', { name: en.work.addMark }),
      )
    })
    await act(async () => {
      fireEvent.click(await screen.findByRole('menuitemcheckbox', { name: 'Working on it' }))
    })
    await settled(client)

    expect(backend.argsOf('update_work')).toEqual([
      { id: IDS.draft, patch: { marks: ['working'] } },
    ])
    // Still the catalogue: the press stayed in the cell.
    expect(within(main).getByRole('table')).toBeInTheDocument()
  })

  it('raises a mark on the ticked works as one batch, dashed where some carry it', async () => {
    backend.answer('mark_works', ({ workIds }) => ({
      changed: (workIds as string[]).length,
      skipped: [],
    }))
    const { client, rowOf } = await open()
    for (const title of ['Paper Lanterns', 'Harbour Lights']) {
      await act(async () => {
        fireEvent.click(within(rowOf(title)).getByRole('checkbox', { name: `Select ${title}` }))
      })
    }
    const bar = screen.getByRole('toolbar', { name: en.catalogue.bulk.label })

    await act(async () => {
      fireEvent.click(within(bar).getByRole('button', { name: en.catalogue.bulk.marks }))
    })
    const working = await screen.findByRole('menuitemcheckbox', { name: /Working on it/ })
    expect(within(working).getByLabelText(en.catalogue.bulk.markSome)).toBeInTheDocument()
    await act(async () => {
      fireEvent.click(working)
    })
    await settled(client)

    expect(backend.argsOf('mark_works')).toEqual([
      { workIds: [IDS.song, IDS.draft], mark: 'working', raised: true },
    ])
  })

  it('reads the total by its letter, and opens what was made from a song (v0.140)', async () => {
    const shown = studio()
    // A copy: the studio's profile is shared by every test.
    shown.profile = {
      ...shown.profile,
      config: { ...shown.profile.config, catalogue_columns: ['id', 'title', 'total', 'derived'] },
    }
    backend = mockBackend(answersFor(shown))
    const { client, rowOf } = await open()
    const song = within(rowOf('Paper Lanterns'))

    // The tier's letter by rank, named by its word.
    expect(song.getByLabelText('Release it')).toHaveTextContent('A')
    // The id is copied whole, and the press stays in the cell.
    expect(song.getByRole('button', { name: new RegExp(en.catalogue.copyId) })).toBeInTheDocument()

    // The clip made from the song, a press away.
    await act(async () => {
      fireEvent.click(song.getByRole('button', { name: 'Open “Paper Lanterns (clip)”' }))
    })
    await settled(client)
    expect(backend.argsOf('get_work')).toContainEqual({ id: IDS.video })
  })

  it('says which value the profile lacks, in place of the count', async () => {
    const { main } = await open()
    const box = within(main).getByRole('textbox', { name: en.works.search })

    await act(async () => {
      fireEvent.change(box, { target: { value: 'tier:nonesuch' } })
    })

    expect(box).toHaveAttribute('aria-invalid', 'true')
    expect(within(main).getByRole('status')).toHaveTextContent(
      'This profile has no tier called "nonesuch".',
    )
  })

  it('brings the bulk bar up under the table and acts on what was ticked', async () => {
    const { client, main, rowOf } = await open()
    const bar = () => screen.queryByRole('toolbar', { name: en.catalogue.bulk.label })
    expect(bar(), 'no bar while nothing is ticked').toBeNull()

    await act(async () => {
      fireEvent.click(
        within(rowOf('Harbour Lights')).getByRole('checkbox', { name: 'Select Harbour Lights' }),
      )
    })

    const shown = bar()
    expect(shown).not.toBeNull()
    // After the table in the document, not before it: the rows keep their
    // place when the first box is ticked.
    const table = within(main).getByRole('table')
    expect(table.compareDocumentPosition(shown!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(table.contains(shown!)).toBe(false)
    expect(within(main).getByText('Harbour Lights', { exact: true }).closest('tr')).toHaveAttribute(
      'aria-selected',
      'true',
    )

    // Every act has its own button, the risky one included.
    const inBar = within(shown!)
    expect(inBar.getByRole('button', { name: en.catalogue.action.delete })).toBeInTheDocument()
    expect(inBar.getByRole('button', { name: en.catalogue.clearSelection })).toBeInTheDocument()

    await act(async () => {
      fireEvent.click(inBar.getByRole('button', { name: en.catalogue.bulk.unschedule }))
    })
    await settled(client)

    expect(backend.argsOf('unschedule_works')).toEqual([{ workIds: [IDS.draft] }])
    // Done with: the ticks go, and the bar with them.
    expect(bar()).toBeNull()
  })

  it('fills a numbered field for what was ticked, and only offers it when the profile numbers one', async () => {
    const first = await open()
    await act(async () => {
      fireEvent.click(
        within(first.rowOf('Harbour Lights')).getByRole('checkbox', {
          name: 'Select Harbour Lights',
        }),
      )
    })
    const fill = en.catalogue.bulk.number.replace('{{field}}', 'Code')
    const bar = () => screen.getByRole('toolbar', { name: en.catalogue.bulk.label })
    expect(within(bar()).queryByRole('button', { name: fill }), 'nothing numbered').toBeNull()
    cleanup()

    // A profile that numbers its songs (ADR 0059).
    const numbered = studio()
    numbered.profile.config.work_meta_fields.unshift({
      key: 'code',
      label: 'Code',
      type: 'text',
      kinds: ['song'],
      numbered_from: 'CAT-001',
    })
    backend = mockBackend({
      ...answersFor(numbered),
      number_works: ({ workIds }) => ({ changed: (workIds as string[]).length, skipped: [] }),
    })
    const { client, rowOf } = await open()
    await act(async () => {
      fireEvent.click(
        within(rowOf('Harbour Lights')).getByRole('checkbox', { name: 'Select Harbour Lights' }),
      )
    })
    await act(async () => {
      fireEvent.click(within(bar()).getByRole('button', { name: fill }))
    })
    await settled(client)

    expect(backend.argsOf('number_works')).toEqual([{ field: 'code', workIds: [IDS.draft] }])
  })

  it("marks a song the guard holds against one booked, and names why in the mark's words", async () => {
    // The guard of repeats (ADR 0054): Harbour Lights has not gone out, and
    // says a rare word Paper Lanterns says on the 22nd - and one more.
    backend.answer('repeat_marks', () => [
      {
        work_id: IDS.draft,
        song_id: IDS.draft,
        level: 'red',
        top: {
          word: 'пульсар',
          level: 'red',
          why: 'rare',
          neighbour_id: IDS.song,
          neighbour_title: 'Paper Lanterns',
          day: '2026-09-22',
          booked: true,
          also: 0,
          kept: false,
        },
        count: 2,
      } satisfies RepeatMark,
    ])
    const { rowOf } = await open()

    // The hint is the mark's name: the level, the word, the other song and
    // its day, and how many more - what a reader who cannot see red hears.
    const mark = await within(rowOf('Harbour Lights')).findByRole('img', {
      name: 'Said lately: пульсар — in “Paper Lanterns”, booked Sep 22, and 1 more',
    })
    expect(mark).toHaveAttribute('data-repeat', 'red')
    expect(mark).toHaveTextContent('2')
    // A song nothing is held against wears no mark.
    expect(within(rowOf('Paper Lanterns')).queryByRole('img', { name: /Said/ })).toBeNull()
  })

  it('attaches a file dropped on a row to that work (v0.172)', async () => {
    backend.answer('attach_asset', ({ source }) => ({ id: String(source) }))
    const { client, rowOf } = await open()
    // The window has no layout here: every box is at the origin, and the
    // point names the row it falls on.
    const row = rowOf('Paper Lanterns')
    document.elementFromPoint = vi.fn(() => row)

    act(() => drop({ payload: { type: 'over', position: { x: 0, y: 0 } } }))
    expect(row).toHaveAttribute('data-work-id', IDS.song)
    expect(row.className).toContain('outline-dashed')

    act(() =>
      drop({
        payload: { type: 'drop', paths: ['D:/in/demo.wav'], position: { x: 0, y: 0 } },
      }),
    )
    await settled(client)
    expect(backend.argsOf('attach_asset')).toEqual([
      { source: 'D:/in/demo.wav', asset: { work_id: IDS.song }, twin: null },
    ])
    expect(row.className).not.toContain('outline-dashed')
  })

  // FR-21, wish 8231 p.1: several files at once are a heap to sort, not one
  // work's files - the matcher opens with them, aimed at the row they
  // landed on.
  it('opens the matcher for several files dropped at once (v0.177)', async () => {
    backend.answer('match_media', () => [])
    const { client, rowOf } = await open()
    const row = rowOf('Paper Lanterns')
    document.elementFromPoint = vi.fn(() => row)

    act(() =>
      drop({
        payload: {
          type: 'drop',
          paths: ['D:/in/suno-7f3a.mp3', 'D:/in/202604112318.png'],
          position: { x: 0, y: 0 },
        },
      }),
    )
    await settled(client)
    expect(await screen.findByRole('dialog', { name: 'Sort files into works' })).toBeInTheDocument()
    expect(backend.argsOf('match_media')).toEqual([
      {
        paths: ['D:/in/suno-7f3a.mp3', 'D:/in/202604112318.png'],
        collectionId: null,
        droppedOn: IDS.song,
      },
    ])
    expect(backend.argsOf('attach_asset')).toEqual([])
  })
})
