import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { noScrollerInAnother } from '@/test/regions'
import { renderApp, settled } from '@/test/render'
import { typeInto } from '@/test/typing'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The shell around every screen: the rail on dowel's NavRail, and the palette
 * with its Actions and Screens. The smoke test opens every screen through it;
 * this presses the shell itself - the parts a refactor of it could quietly
 * disconnect while every screen still opened.
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  mockBackend(answersFor(studio()))
  // The rail's width and the theme are the machine's, kept in storage: each
  // test starts from a full rail and the system theme.
  localStorage.clear()
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
  document.documentElement.classList.remove('light', 'dark')
})

/** The window at `path`, once the rail is drawn. */
async function open(path: string) {
  const view = renderApp(path)
  await settled(view.client)
  await screen.findByRole('navigation', { name: en.nav.screens })
  return view
}

const rail = () => screen.getByRole('navigation', { name: en.nav.screens })

/** The palette, opened the way a hand opens it. */
async function palette() {
  act(() => {
    fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true })
  })
  return screen.findByRole('dialog', { name: en.search.title })
}

describe('the rail', () => {
  it('lights the catalogue while a work is open', async () => {
    await open(`/works/${IDS.song}`)
    expect(within(rail()).getByRole('link', { name: en.nav.catalogue })).toHaveAttribute(
      'aria-current',
      'page',
    )
  })

  it('keeps every name when it folds to icons', async () => {
    await open('/dashboard')
    fireEvent.click(screen.getByRole('button', { name: en.shell.collapseMenu }))

    // The words leave the screen, not the entries: each is still named.
    expect(within(rail()).getByRole('link', { name: en.nav.dashboard })).toHaveAttribute(
      'aria-current',
      'page',
    )
    expect(screen.getByRole('button', { name: en.shell.expandMenu })).toBeInTheDocument()
  })

  it('switches the theme from its own entry, and names the new one', async () => {
    await open('/dashboard')
    const appearance = screen.getByRole('navigation', { name: en.nav.appearance })
    fireEvent.click(within(appearance).getByRole('button', { name: en.themeName.system }))

    expect(document.documentElement).toHaveClass('light')
    expect(within(appearance).getByRole('button', { name: en.themeName.light })).toBeInTheDocument()
  })
})

describe('the palette', () => {
  it('lights the first answer to what was typed, and Enter opens it (v0.198)', async () => {
    await open('/dashboard')
    const box = await palette()
    const field = within(box).getByRole('combobox')
    // Typed, as a hand types it: the highlight follows typing, not a value set.
    typeInto(field, en.nav.trash)

    // Asked for again each time: the row moves to the top group once the query
    // settles, and is drawn anew there.
    await waitFor(() =>
      expect(within(box).getByRole('option', { name: new RegExp(en.nav.trash) })).toHaveAttribute(
        'data-highlighted',
      ),
    )
    fireEvent.keyDown(field, { key: 'Enter' })

    await waitFor(() => expect(screen.queryByRole('dialog', { name: en.search.title })).toBeNull())
    expect(await screen.findByText(en.trash.hint)).toBeInTheDocument()
  })

  it('lights a work found by the search, which answers after the typing settles (v0.201)', async () => {
    // Found by the search, not among the actions: the list stood empty while
    // the search was asked, and the highlight went out with it (live, 0.198).
    mockBackend({
      ...answersFor(studio()),
      search: () => [
        {
          kind: 'work',
          entity_id: IDS.song,
          work_id: IDS.song,
          work_title: 'Paper Lanterns',
          title: 'Paper Lanterns',
          about: { type: 'work', kind: 'song', status: 'draft' },
          rank: 0,
        },
      ],
    })
    await open('/dashboard')
    const box = await palette()
    const field = within(box).getByRole('combobox')
    typeInto(field, 'Paper Lanterns')

    const first = await within(box).findByRole('option', { name: /Paper Lanterns/ })
    await waitFor(() => expect(first).toHaveAttribute('data-highlighted'))
    fireEvent.keyDown(field, { key: 'Enter' })

    await waitFor(() => expect(screen.queryByRole('dialog', { name: en.search.title })).toBeNull())
  })

  it('says by what a work was found when its title does not hold the word (v0.197)', async () => {
    mockBackend({
      ...answersFor(studio()),
      search: () => [
        {
          kind: 'work',
          entity_id: IDS.song,
          work_id: IDS.song,
          work_title: 'Paper Lanterns',
          title: 'Paper Lanterns',
          about: { type: 'work', kind: 'song', status: 'draft' },
          rank: 0,
          excerpt: '…lanterns over a winter harbour…',
        },
        {
          kind: 'work',
          entity_id: IDS.video,
          work_id: IDS.video,
          work_title: 'Winter harbour',
          title: 'Winter harbour',
          about: { type: 'work', kind: 'video', status: 'draft' },
          rank: 1,
        },
      ],
    })
    await open('/dashboard')
    const box = await palette()
    // As tall as the window leaves it, not a fixed 24rem.
    expect(box.className).toContain('44rem')

    fireEvent.change(within(box).getByRole('combobox'), { target: { value: 'winter' } })
    const found = await within(box).findByRole('option', { name: /Paper Lanterns/ })
    expect(found).toHaveTextContent('…lanterns over a winter harbour…')
    const named = within(box).getByRole('option', { name: /Winter harbour/ })
    expect(named.textContent).not.toContain('…')
  })

  it('finds a word of the register, says what it is, and opens it there (v0.244)', async () => {
    const workspace = studio()
    mockBackend({
      ...answersFor(workspace),
      search: () => [
        {
          kind: 'term',
          entity_id: 'term-lamp',
          work_id: null,
          work_title: '',
          title: 'lamp',
          about: { type: 'term', kind: 'noun', strictness: 'ban' },
          rank: 0,
          excerpt: 'lamp lantern the harbour',
        },
      ],
    })
    await open('/dashboard')
    const box = await palette()
    fireEvent.change(within(box).getByRole('combobox'), { target: { value: 'lantern' } })

    const found = await within(box).findByRole('option', { name: /lamp/ })
    expect(within(box).getByText(en.search.group.term)).toBeInTheDocument()
    expect(found).toHaveTextContent(`${en.register.kinds.noun} · ${en.register.strictnesses.ban}`)
    expect(found).toHaveTextContent('lamp lantern the harbour')
    fireEvent.click(found)
    await waitFor(() => expect(screen.queryByRole('dialog', { name: en.search.title })).toBeNull())
    expect(await screen.findByRole('textbox', { name: en.register.search })).toBeInTheDocument()
  })

  it('opened on nothing, lists what can be done and where to go', async () => {
    await open('/dashboard')
    const box = await palette()

    expect(within(box).getByText(en.search.group.action)).toBeInTheDocument()
    expect(within(box).getByText(en.search.group.screen)).toBeInTheDocument()
    expect(within(box).getByRole('option', { name: en.works.newTitle })).toBeInTheDocument()
    expect(within(box).getByRole('option', { name: en.nav.trash })).toBeInTheDocument()
  })

  it('scrolls its hits in one box, so the wheel reaches them', async () => {
    // A list too short to scroll, inside a column that did, took the wheel
    // and moved nothing until v0.90.1; only the bar moved the hits.
    await open('/dashboard')
    noScrollerInAnother(await palette(), 'the palette')
  })

  it('opens a screen found by its name', async () => {
    const { client } = await open('/dashboard')
    const box = await palette()
    fireEvent.change(within(box).getByRole('combobox'), { target: { value: 'cal' } })

    // Narrowed once the query settles: a screen whose name does not have the
    // letters goes, and the one that begins with them stays.
    await waitFor(() => {
      expect(within(box).queryByRole('option', { name: en.nav.trash })).toBeNull()
    })
    fireEvent.click(within(box).getByRole('option', { name: en.nav.calendar }))
    await settled(client)

    expect(screen.queryByRole('dialog', { name: en.search.title })).toBeNull()
    expect(within(rail()).getByRole('link', { name: en.nav.calendar })).toHaveAttribute(
      'aria-current',
      'page',
    )
  })

  it('stands a screen called what was typed over the hits, and the rest under them (v1.37)', async () => {
    let answer: (hits: unknown[]) => void = () => undefined
    mockBackend({
      ...answersFor(studio()),
      search: () => new Promise((resolve) => (answer = resolve)),
    })
    await open('/dashboard')
    const box = await palette()
    typeInto(within(box).getByRole('combobox'), 'ca')
    const named = () => within(box).getAllByRole('option')

    // Before the search answers: the screens so called, and nothing that
    // would move down when it does.
    await waitFor(() => expect(named()[0]).toHaveTextContent(en.nav.catalogue))
    const early = named().map((row) => row.textContent)
    expect(named()[0]).toHaveAttribute('data-highlighted')

    act(() => {
      answer([
        {
          kind: 'work',
          entity_id: IDS.song,
          work_id: IDS.song,
          work_title: 'Paper Lanterns',
          title: 'Paper Lanterns',
          about: { type: 'work', kind: 'song', status: 'draft' },
          rank: 0,
        },
      ])
    })
    await within(box).findByRole('option', { name: /Paper Lanterns/ })
    const rows = named().map((row) => row.textContent)
    expect(rows.slice(0, early.length)).toEqual(early)
    expect(rows[early.length]).toContain('Paper Lanterns')
    expect(named()[0]).toHaveAttribute('data-highlighted')
  })

  it('offers the open work its score, and the shortcuts among its actions', async () => {
    await open(`/works/${IDS.song}`)
    const box = await palette()

    const [scoring] = en.search.action.score.split('{{title}}')
    expect(
      within(box).getByRole('option', { name: (name) => name.startsWith(scoring!) }),
    ).toBeInTheDocument()
    fireEvent.click(within(box).getByRole('option', { name: en.keys.title }))

    expect(await screen.findByRole('dialog', { name: en.keys.title })).toBeInTheDocument()
  })
})

describe('the keys', () => {
  it('jumps to a screen by G and its letter, by the place of the keys', async () => {
    // On a Russian layout the G key types п and the D key в: a jump read off
    // the letter was dead while the owner typed in Russian (wish 4308).
    await open('/dashboard')
    act(() => {
      fireEvent.keyDown(document.body, { key: 'п', code: 'KeyG' })
      fireEvent.keyDown(document.body, { key: 'в', code: 'KeyD' })
    })
    // D is the dashboard's own letter, so the jump goes nowhere new; K is
    // the calendar's.
    act(() => {
      fireEvent.keyDown(document.body, { key: 'п', code: 'KeyG' })
      fireEvent.keyDown(document.body, { key: 'л', code: 'KeyK' })
    })
    await waitFor(() =>
      expect(within(rail()).getByRole('link', { name: en.nav.calendar })).toHaveAttribute(
        'aria-current',
        'page',
      ),
    )
  })

  it('lists in the sheet the keys that work, written from the commands', async () => {
    await open('/dashboard')
    act(() => {
      fireEvent.keyDown(document.body, { key: '?', code: 'Slash', shiftKey: true })
    })
    const sheet = await screen.findByRole('dialog', { name: en.keys.title })

    // A screen and its sequence, the palette's key and undo: one list for the
    // keyboard, the palette and the sheet.
    const row = (label: string) => within(sheet).getByText(label).closest('div')!
    expect(row(en.nav.calendar)).toHaveTextContent(/G\W*K/)
    expect(row(en.keys.action.search)).toBeInTheDocument()
    expect(row(en.keys.action.undo)).toBeInTheDocument()
    // What keys cannot say comes after the list.
    expect(within(sheet).getByText(en.keys.action.stressCaret)).toBeInTheDocument()
  })
})
