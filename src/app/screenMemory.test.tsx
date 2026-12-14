import { beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { QueryClient } from '@tanstack/react-query'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A screen gone back to from the rail is as it was left, for as long as the
 * window is open; its lit entry pressed again starts it afresh (v0.197,
 * ADR 0117).
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  mockBackend(answersFor(studio()))
})

/** A screen's entry in the rail, in whichever of its runs it stands. */
const rail = (name: string) =>
  [en.nav.screens, en.nav.library, en.nav.data]
    .flatMap((run) =>
      within(screen.getByRole('navigation', { name: run })).queryAllByRole('link', { name }),
    )
    .at(0)!

async function byRail(client: QueryClient, name: string) {
  fireEvent.click(rail(name))
  await settled(client)
}

/** Scrolls a box as a reader would. */
function scrollTo(box: HTMLElement, top: number) {
  act(() => {
    box.scrollTop = top
    box.dispatchEvent(new Event('scroll'))
  })
}

describe('settings, gone back to from the rail', () => {
  it('opens on the section it was left on, and on General when pressed again', async () => {
    const { client } = renderApp('/settings/general')
    await settled(client)
    fireEvent.click(
      await screen.findByRole('link', { name: new RegExp(`^${en.settings.section.profile}`) }),
    )
    await settled(client)
    const section = (name: string) => screen.findByRole('group', { name })
    await section(en.settings.section.profile)

    await byRail(client, en.nav.catalogue)
    await byRail(client, en.nav.data)
    await section(en.settings.section.profile)

    await byRail(client, en.nav.data)
    await section(en.settings.section.general)
    expect(screen.queryByRole('group', { name: en.settings.section.profile })).toBeNull()
  })
})

describe('notes, gone back to from the rail', () => {
  it('finds the kind, the search and the note it was left with', async () => {
    const { client } = renderApp('/notes?kind=note')
    await settled(client)
    fireEvent.change(await screen.findByRole('textbox', { name: en.notes.search }), {
      target: { value: 'tide' },
    })
    fireEvent.click(await screen.findByText('A song about tides'))
    await settled(client)
    const note = () => screen.queryByRole('group', { name: en.notes.bodyLabel })
    await waitFor(() => expect(note()).not.toBeNull())

    await byRail(client, en.nav.canon)
    expect(note()).toBeNull()
    await byRail(client, en.nav.notes)
    await waitFor(() => expect(note()).not.toBeNull())
    expect(screen.getByRole('textbox', { name: en.notes.search })).toHaveValue('tide')
    const kinds = screen.getByRole('group', { name: en.notes.kind })
    expect(within(kinds).getByRole('button', { name: /^Note/ })).toHaveAttribute(
      'aria-pressed',
      'true',
    )

    // Pressed again: the screen from its start.
    await byRail(client, en.nav.notes)
    expect(note()).toBeNull()
    expect(screen.getByRole('textbox', { name: en.notes.search })).toHaveValue('')
  })
})

describe('the canon, gone back to from the rail', () => {
  it('finds the card open, as read, under the lens it was left with', async () => {
    const { client } = renderApp(`/canon/${IDS.character}`)
    await settled(client)
    const main = await screen.findByRole('main')
    await within(main).findByText('A long grey coat', { exact: false })
    fireEvent.click(screen.getByRole('button', { name: en.canon.howAiReads }))
    fireEvent.click(await screen.findByRole('radio', { name: en.canon.lensName.cover }))
    // The card's own body: its pane's box that scrolls, named by its title.
    const card = () => screen.getByRole('group', { name: 'The lantern keeper' })
    scrollTo(card(), 212)

    await byRail(client, en.nav.catalogue)
    expect(screen.queryByRole('group', { name: 'The lantern keeper' })).toBeNull()
    await byRail(client, en.nav.canon)
    await within(await screen.findByRole('main')).findByText('A long grey coat', { exact: false })
    // The button names the lens it reads through.
    const lens = en.canon.howAiReadsAs.replace('{{lens}}', en.canon.lensName.cover)
    expect(screen.getByRole('button', { name: lens })).toHaveAttribute('aria-pressed', 'true')
    await waitFor(() => expect(card().scrollTop).toBe(212))
  })
})

describe('the palette', () => {
  it('goes to a screen the way the rail does', async () => {
    const { client } = renderApp('/settings/profile')
    await settled(client)
    await byRail(client, en.nav.catalogue)
    act(() => {
      fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true })
    })
    const box = await screen.findByRole('dialog', { name: en.search.title })
    fireEvent.click(within(box).getByRole('option', { name: en.nav.data }))
    await settled(client)
    expect(await screen.findByRole('group', { name: en.settings.section.profile })).toBeVisible()
  })
})
