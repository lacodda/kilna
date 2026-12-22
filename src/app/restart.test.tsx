import { beforeEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import { forgetSpace } from '@/lib/spaceStore'
import { forgetTrail } from '@/lib/trail'
import en from '@/i18n/locales/en.json'

/*
 * kilna started again opens where it was closed, in each space (v0.245,
 * ADR 0141): the screen, what it was narrowed by, how far it was scrolled and
 * the way back from it.
 */

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  backend = mockBackend(answersFor(studio()))
})

/** The window closed, and kilna started again: its address is the root. */
async function restarted() {
  act(() => void window.dispatchEvent(new Event('pagehide')))
  cleanup()
  sessionStorage.clear()
  forgetTrail()
  forgetSpace()
  const { client } = renderApp('/')
  // The shell is drawn once the window knows where it opens.
  await screen.findByRole('navigation', { name: en.shell.trail })
  await settled(client)
  return client
}

const crumbs = () => screen.getByRole('navigation', { name: en.shell.trail })
const step = (name: string) => screen.getByRole('button', { name })

describe('kilna started again', () => {
  it('opens on the dashboard the first time', async () => {
    renderApp('/')
    await screen.findByRole('navigation', { name: en.shell.trail })
    expect(within(crumbs()).getByText(en.nav.dashboard)).toBeInTheDocument()
  })

  it('opens the work it was closed on, and leads back to where it was opened from', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    fireEvent.click(screen.getByRole('link', { name: en.nav.catalogue }))
    await settled(client)
    fireEvent.change(screen.getByRole('textbox', { name: en.works.search }), {
      target: { value: 'Harbour' },
    })
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(within(main).getByText('Harbour Lights', { exact: true }))
    await settled(client)

    const again = await restarted()
    expect(within(crumbs()).getByText('Harbour Lights')).toBeInTheDocument()
    expect(await screen.findByRole('heading', { level: 1 })).toHaveTextContent('Harbour Lights')
    // No history of this window's leads there, so the way back is a step on.
    expect(step(en.keys.action.back)).toBeDisabled()
    const back = within(crumbs()).getByRole('link', { name: en.nav.catalogue })
    fireEvent.click(back)
    await settled(again)
    expect(screen.getByRole('textbox', { name: en.works.search })).toHaveValue('Harbour')
    expect(step(en.keys.action.back)).toBeEnabled()
  })

  it('opens on the dashboard when the work it was closed on is gone', async () => {
    const { client } = renderApp(`/works/${IDS.song}`)
    await settled(client)
    backend.answer('get_work', () => null)
    await restarted()
    expect(within(crumbs()).getByText(en.nav.dashboard)).toBeInTheDocument()
  })

  it('goes back from the rail to a screen as it was left before', async () => {
    const { client } = renderApp('/settings/profile')
    await settled(client)
    fireEvent.click(screen.getByRole('link', { name: en.nav.catalogue }))
    await settled(client)
    const again = await restarted()
    fireEvent.click(screen.getByRole('link', { name: en.nav.data }))
    await settled(again)
    expect(await screen.findByRole('group', { name: en.settings.section.profile })).toBeVisible()
  })
})

describe('the calendar, after a restart', () => {
  const month = () => screen.getByRole('heading', { level: 1 }).textContent
  const turn = async (key: string) => {
    act(() => void fireEvent.keyDown(document.body, { key, code: key }))
    await waitFor(() => undefined)
  }

  it('stands on the month it was left on, and not on one gone by since', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    const now = month()
    await turn('PageDown')
    const ahead = month()
    expect(ahead).not.toBe(now)
    const again = await restarted()
    expect(month()).toBe(ahead)

    // Left on this month, and started again two months later.
    await turn('PageUp')
    await settled(again)
    expect(month()).toBe(now)
    const later = new Date(NOW)
    later.setMonth(later.getMonth() + 2)
    vi.setSystemTime(later)
    await restarted()
    expect(month()).not.toBe(now)
    expect(month()).not.toBe(ahead)
  })
})

describe('the works opened lately', () => {
  const open = async (client: Parameters<typeof settled>[0], id: string) => {
    act(() => void fireEvent.keyDown(document.body, { key: 'Tab', code: 'Tab', ctrlKey: true }))
    const menu = await screen.findByRole('menu')
    // Enter is all it takes to go to the one before.
    await waitFor(() => expect(within(menu).getAllByRole('menuitem')[0]).toHaveFocus())
    const rows = within(menu).queryAllByRole('menuitem')
    const row = rows.find((one) => one.textContent?.includes(id))
    const names = rows.map((one) => one.textContent)
    if (row === undefined) return names
    fireEvent.click(row)
    await settled(client)
    return names
  }

  it('are on the dashboard and one key away from anywhere, less the one open', async () => {
    const first = renderApp(`/works/${IDS.song}`)
    await settled(first.client)
    cleanup()
    forgetTrail()
    const { client } = renderApp(`/works/${IDS.video}`)
    await settled(client)
    // The one open is not offered; the one before it is first.
    const names = await open(client, 'Paper Lanterns')
    expect(names).toHaveLength(1)
    expect(names[0]).toContain('Paper Lanterns')
    expect(await screen.findByRole('heading', { level: 1 })).toHaveTextContent('Paper Lanterns')

    fireEvent.click(screen.getByRole('link', { name: en.nav.dashboard }))
    await settled(client)
    const lately = screen.getByText(en.dashboard.recent).closest('header')!.parentElement!
    expect(within(lately).getAllByRole('listitem')).toHaveLength(2)
    fireEvent.click(within(lately).getAllByRole('button')[1]!)
    await settled(client)
    expect(screen.queryByText(en.dashboard.recent)).toBeNull()
  })
})
