import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { RepeatMark, Work, WorkPatch } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The card's header: the marks raised on a work, the way to raise another,
 * and the numbers beside the tabs.
 *
 * Until v0.80 every mark the profile knows stood in the header as a switch,
 * raised or not, and four of the tabs' numbers came from four whole lists.
 * These open a card against the fake studio, where "Paper Lanterns" carries
 * one mark ("Working on it") of the three the Studio profile defines.
 */

let backend: Backend
let written: WorkPatch[]
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  written = []
  backend = mockBackend({
    ...answersFor(workspace),
    // Kept, as the backend keeps it: a read after the write sees it.
    update_work: ({ id, patch }) => {
      written.push(patch as WorkPatch)
      const index = workspace.works.findIndex((w) => w.id === id)
      workspace.works[index] = { ...workspace.works[index]!, ...(patch as Partial<Work>) }
      return workspace.works[index]
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
})

/** The header of the card for `workId`, once everything it asks has answered. */
async function openCard(workId: string): Promise<HTMLElement> {
  const { client } = renderApp(`/works/${workId}/overview`)
  await settled(client)
  const title = await screen.findByRole('heading', { level: 1, name: /^Paper Lanterns/ })
  await settled(client)
  return title.closest('header')!
}

describe("the card's header", () => {
  it('draws the raised marks as their icons, each named by its mark, none of the rest', async () => {
    const header = await openCard(IDS.song)

    // An image named by the mark, not its word on the row (v0.90.1).
    expect(within(header).getByRole('img', { name: 'Working on it' })).toBeInTheDocument()
    expect(within(header).queryByText('Working on it')).toBeNull()
    expect(within(header).queryByRole('img', { name: 'Not sure' })).toBeNull()
    expect(within(header).queryByRole('img', { name: 'The good one' })).toBeNull()
  })

  it('takes a mark off from the menu behind its tile', async () => {
    const header = await openCard(IDS.song)

    fireEvent.click(
      within(header).getByRole('button', {
        name: en.work.marksRaised.replace('{{marks}}', 'Working on it'),
      }),
    )
    const menu = await screen.findByRole('menu')
    const working = within(menu).getByRole('menuitemcheckbox', { name: 'Working on it' })
    expect(working).toHaveAttribute('aria-checked', 'true')
    fireEvent.click(working)

    await waitFor(() => expect(written).toEqual([{ marks: [] }]))
  })

  it('raises a mark from the same menu, keeping the ones already up', async () => {
    const header = await openCard(IDS.song)

    fireEvent.click(
      within(header).getByRole('button', {
        name: en.work.marksRaised.replace('{{marks}}', 'Working on it'),
      }),
    )
    const menu = await screen.findByRole('menu')
    const unsure = within(menu).getByRole('menuitemcheckbox', { name: 'Not sure' })
    expect(unsure).toHaveAttribute('aria-checked', 'false')
    fireEvent.click(unsure)

    await waitFor(() => expect(written).toEqual([{ marks: ['working', 'unsure'] }]))
  })

  it('stands in for the marks with "+ Mark" while none is raised', async () => {
    workspace.works.find((w) => w.id === IDS.song)!.marks = []
    const header = await openCard(IDS.song)

    fireEvent.click(within(header).getByRole('button', { name: en.work.addMark }))
    const menu = await screen.findByRole('menu')
    fireEvent.click(within(menu).getByRole('menuitemcheckbox', { name: 'The good one' }))

    await waitFor(() => expect(written).toEqual([{ marks: ['favourite'] }]))
  })

  it('numbers every tab from one answer, and marks the comments that wait', async () => {
    const header = await openCard(IDS.video)
    const tabs = within(header).getByRole('navigation', { name: en.card.tabs })

    expect(backend.argsOf('card_counts')).toContainEqual({ workId: IDS.video })
    // The video was made from the song, and its one comment waits.
    expect(within(tabs).getByRole('link', { name: /^Links\s*1$/ })).toBeInTheDocument()
    const comments = within(tabs).getByRole('link', { name: /^Comments\s*1$/ })
    expect(within(comments).getByText('1')).toHaveAttribute('title')
    // Nothing to count, nothing beside it.
    expect(within(tabs).getByRole('link', { name: /^Overview$/ })).toBeInTheDocument()
  })
})

describe('where a work stands, said in its header', () => {
  it('says which publication a song stands on, beside its status', async () => {
    // What the backend would have made of the audio booked for the 22nd.
    workspace.works.find((w) => w.id === IDS.song)!.status = 'scheduled'
    const header = await openCard(IDS.song)

    const chip = await within(header).findByText('Scheduled · as audio Sep 22')
    expect(chip).toHaveAttribute('title', 'Booked as “Paper Lanterns — audio” for Sep 22')
  })

  it('says a status set by hand plainly, whatever went out', async () => {
    workspace.works.find((w) => w.id === IDS.song)!.status = 'shelved'
    const header = await openCard(IDS.song)

    expect(within(header).getByText('Shelved')).toBeInTheDocument()
    expect(within(header).queryByText(/as audio/)).toBeNull()
  })

  it("says an audio's variant by its answer, beside its kind", async () => {
    const header = await openCard(IDS.audio)

    expect(within(header).getByText('Audio')).toBeInTheDocument()
    expect(within(header).getByText('Variant: Original')).toBeInTheDocument()
    // Its status is its own: an audio goes out itself.
    expect(within(header).getByText('Scheduled')).toBeInTheDocument()
  })

  it('names the song a publication goes out for, one click away', async () => {
    const header = await openCard(IDS.audio)

    const back = await within(header).findByRole('link', { name: 'from “Paper Lanterns”' })
    expect(back).toHaveAttribute('href', `/works/${IDS.song}`)
  })

  it('names nothing a song goes out for: it goes out as its publications', async () => {
    const song = await openCard(IDS.song)
    await within(song).findByText('Song')
    expect(within(song).queryByRole('link', { name: /^from / })).toBeNull()
  })

  it("offers a song's publications in its menu, and no second song", async () => {
    const song = await openCard(IDS.song)
    fireEvent.click(within(song).getByRole('button', { name: 'Paper Lanterns' }))
    const menu = await screen.findByRole('menu')
    const offered = within(menu)
      .getAllByRole('menuitem')
      .map((item) => item.textContent)
    expect(offered).toEqual(
      expect.arrayContaining(['Make a video', 'Make an audio', 'Make a short']),
    )
    expect(offered).not.toContain('Make a song')
  })

  // 8108 (v0.203): the link copied from a card names its space, so it opens
  // the work from outside the window - in a portable copy's own scheme, so
  // it opens the copy that holds the space.
  it('copies a link that names the space, in the scheme of the copy that gave it', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.assign(navigator, { clipboard: { writeText } })
    for (const [scheme, expected] of [
      ['kilna', `kilna://Studio/work/${IDS.song}`],
      ['kilna-copy0a1b2c3d4e', `kilna-copy0a1b2c3d4e://Studio/work/${IDS.song}`],
    ] as const) {
      cleanup()
      writeText.mockClear()
      const current = answersFor(workspace).current_space!({}) as Record<string, unknown>
      backend.answer('current_space', () => ({ ...current, link_scheme: scheme }))
      const song = await openCard(IDS.song)
      fireEvent.click(within(song).getByRole('button', { name: 'Paper Lanterns' }))
      fireEvent.click(await screen.findByRole('menuitem', { name: en.work.copyLink }))
      await waitFor(() => expect(writeText).toHaveBeenCalledWith(expected))
    }
  })

  it("wears the guard's mark: a song its own, a publication its song's", async () => {
    // The guard of repeats (ADR 0054) answers every work's mark at once; the
    // audio made from the song wears the song's.
    const top = {
      word: 'пульсар',
      level: 'red',
      why: 'rare',
      neighbour_id: 'w-tide',
      neighbour_title: 'Tide',
      day: '2026-09-20',
      booked: false,
      also: 0,
      kept: false,
    } as const
    backend.answer('repeat_marks', () =>
      [IDS.song, IDS.audio].map((workId): RepeatMark => ({
        work_id: workId,
        song_id: IDS.song,
        level: 'red',
        top,
        count: 3,
      })),
    )
    const name = 'Said lately: пульсар — in “Tide”, out Sep 20, and 2 more'

    const song = await openCard(IDS.song)
    const mark = await within(song).findByRole('img', { name })
    expect(mark).toHaveTextContent('3 repeats')
    cleanup()

    const audio = await openCard(IDS.audio)
    expect(await within(audio).findByRole('img', { name })).toBeInTheDocument()
  })
})

// v0.166: what a work is and where it stands are picked from their chips,
// where they are read - the fields widget no longer repeats them.
describe('the chips that pick', () => {
  it('change the status from its chip, and the kind from its own', async () => {
    const header = await openCard(IDS.song)

    fireEvent.click(within(header).getByRole('button', { name: /^Status: / }))
    const statuses = await screen.findByRole('group', { name: new RegExp(`^${en.work.status}`) })
    const other = within(statuses)
      .getAllByRole('menuitem')
      .find((row) => !row.textContent.includes('Scheduled'))!
    fireEvent.click(other)
    await waitFor(() => {
      expect(written.some((patch) => typeof patch.status === 'string')).toBe(true)
    })

    fireEvent.click(within(header).getByRole('button', { name: /^Kind: / }))
    const kinds = await screen.findByRole('group', { name: en.work.kind })
    fireEvent.click(within(kinds).getByRole('menuitem', { name: 'Video' }))
    await waitFor(() => {
      expect(written).toContainEqual({ kind: 'video' })
    })
  })

  it('leave no second box for either on the overview', async () => {
    await openCard(IDS.song)
    const main = screen.getByRole('main')
    expect(within(main).queryByRole('combobox', { name: en.work.status })).toBeNull()
    expect(within(main).queryByRole('combobox', { name: en.work.kind })).toBeNull()
  })
})

describe('the vibe a card shows (v0.169)', () => {
  it('draws the one it takes from its song before the catalogue has answered', async () => {
    const song = workspace.works.find((work) => work.id === IDS.song)!
    song.vibe = { mood: 'melancholy' }
    // The catalogue never answers: the card asks for its own work alone.
    backend.answer('catalogue', () => new Promise(() => undefined))
    // Nothing waits for the screen to settle here: with the catalogue
    // unanswered it never does.
    renderApp(`/works/${IDS.video}/overview`)

    const mark = (await screen.findAllByRole('img', { name: /Melancholy/ }, { timeout: 8000 }))[0]!
    expect(mark.closest('header')).not.toBeNull()
    expect(backend.argsOf('shown_vibe')).toContainEqual({ id: IDS.video })
  })

  it('says how many rules of the space the work breaks, and opens what they are', async () => {
    const broken = (label: string, severity: 'warn' | 'error') => ({
      rule_id: label,
      label,
      field: 'title',
      metric: 'char_len',
      severity,
      scope: 'item',
      work_id: IDS.song,
      title: 'Paper Lanterns',
      measured: 14,
      value: null,
      expected: '<= 10',
    })
    backend.answer('check_quotas', () => ({
      rules: 3,
      works: 1,
      findings: [broken('Short titles', 'warn'), broken('One word', 'error')],
    }))
    const header = await openCard(IDS.song)
    expect(backend.argsOf('check_quotas')[0]).toEqual({ subject: { work_id: IDS.song } })

    fireEvent.click(within(header).getByRole('button', { name: '2 quotas broken' }))
    const report = await screen.findByRole('dialog')
    expect(await within(report).findByText('Short titles')).toBeInTheDocument()
    expect(within(report).getByText('One word')).toBeInTheDocument()
  })

  it('says nothing of the quotas while every rule holds', async () => {
    backend.answer('check_quotas', () => ({ rules: 3, works: 1, findings: [] }))
    const header = await openCard(IDS.song)
    expect(backend.argsOf('check_quotas')).not.toHaveLength(0)
    expect(within(header).queryByText(/quota/)).toBeNull()
  })
})

/*
 * After a rename, what is named by the old title is offered to follow it:
 * folders to move (v0.172) and, since v0.191, the files of a folder several
 * works share, named after the work (wish 9723).
 */
describe('a rename, followed', () => {
  const shared = 'D:\\media\\month'
  const renamed = (from: string, to: string) => ({
    work_id: IDS.song,
    title: 'Paper Boats',
    from: `${shared}\\${from}`,
    to: `${shared}\\${to}`,
    file: true,
  })

  it('offers to rename the files a shared folder names after the old title', async () => {
    const moves = [
      renamed('Paper Lanterns.wav', 'Paper Boats.wav'),
      renamed('Paper Lanterns (2).wav', 'Paper Boats (2).wav'),
    ]
    backend.answer('work_folder_moves', () => moves)
    backend.answer('move_work_folders', () => moves)
    const header = await openCard(IDS.song)

    fireEvent.click(within(header).getByRole('button', { name: en.work.rename }))
    const box = within(header).getByRole('textbox', { name: en.work.title })
    fireEvent.change(box, { target: { value: 'Paper Boats' } })
    fireEvent.keyDown(box, { key: 'Enter' })

    const dialog = await screen.findByRole('dialog', {
      name: en.folder.renameFilesTitle_other.replace('{{count}}', '2'),
    })
    // The folder once, then each file by name: before and after.
    expect(within(dialog).getAllByText(shared)).toHaveLength(1)
    expect(within(dialog).getByText('Paper Lanterns (2).wav → Paper Boats (2).wav')).toBeVisible()
    fireEvent.click(within(dialog).getByRole('button', { name: en.folder.renameConfirm }))

    expect(
      await screen.findByText(en.folder.renamedFiles_other.replace('{{count}}', '2')),
    ).toBeVisible()
    expect(backend.argsOf('move_work_folders')).toEqual([
      { workId: IDS.song, oldTitle: 'Paper Lanterns' },
    ])
  })

  // v0.218 (8864 p.3): an undo of the rename gives the title back, and the
  // folder that followed the rename is offered back with it - kilna's undo
  // does not reach the disk, so it asks, as the rename did.
  it('offers the folder back when the rename is undone', async () => {
    const folder = (from: string, to: string) => ({
      work_id: IDS.song,
      title: to,
      from: `D:\\media\\${from}`,
      to: `D:\\media\\${to}`,
      file: false,
    })
    const moves = ({ oldTitle }: { oldTitle?: unknown }) =>
      oldTitle === 'Paper Lanterns'
        ? [folder('Paper Lanterns', 'Paper Boats')]
        : [folder('Paper Boats', 'Paper Lanterns')]
    backend.answer('work_folder_moves', moves)
    backend.answer('move_work_folders', moves)
    backend.answer('last_undoable', () => ({
      undoable: {
        operationId: 'op-rename',
        action: 'undo.work.update',
        params: { title: 'Paper Boats' },
        also: 0,
      },
      stoppedBy: null,
    }))
    backend.answer('undo_last', () => {
      workspace.works.find((work) => work.id === IDS.song)!.title = 'Paper Lanterns'
      return { operationId: 'op-rename', action: 'undo.work.update', params: {}, also: 0 }
    })
    const offered = () =>
      screen.findByRole('dialog', { name: en.folder.moveTitle_one.replace('{{count}}', '1') })
    const header = await openCard(IDS.song)

    fireEvent.click(within(header).getByRole('button', { name: en.work.rename }))
    const box = within(header).getByRole('textbox', { name: en.work.title })
    fireEvent.change(box, { target: { value: 'Paper Boats' } })
    fireEvent.keyDown(box, { key: 'Enter' })
    fireEvent.click(within(await offered()).getByRole('button', { name: en.folder.moveConfirm }))
    await screen.findByText(en.folder.moved_one)

    // The toast's own undo, as a hand takes it back.
    fireEvent.click(await screen.findByRole('button', { name: en.toast.undo }))

    await screen.findByRole('heading', { level: 1, name: /^Paper Lanterns/ })
    fireEvent.click(within(await offered()).getByRole('button', { name: en.folder.moveConfirm }))
    await waitFor(() =>
      expect(backend.argsOf('move_work_folders')).toEqual([
        { workId: IDS.song, oldTitle: 'Paper Lanterns' },
        { workId: IDS.song, oldTitle: 'Paper Boats' },
      ]),
    )
  })
})
