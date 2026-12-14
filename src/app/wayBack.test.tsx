import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Back leads where the work was opened from (v0.194, ADR 0114): named by the
 * place, as a step back through the history, with the place found as it was
 * left; a tab is changed in place, so the history holds the work once.
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  mockBackend(answersFor(studio()))
})

afterEach(() => {
  vi.useRealTimers()
})

const rail = () => screen.getByRole('navigation', { name: en.nav.screens })
const trail = () => screen.getByRole('navigation', { name: en.shell.trail })
const queueSearch = () => screen.getByRole('textbox', { name: en.calendar.queueSearch })
const backTo = (place: string) =>
  screen.getByRole('link', { name: en.nav.backTo.replace('{{place}}', place) })

/** The calendar, with the queue searched and the booked song opened from it. */
async function openedFromTheCalendar() {
  const { client } = renderApp('/calendar')
  await settled(client)
  fireEvent.change(queueSearch(), { target: { value: 'lantern' } })

  const main = await screen.findByRole('main')
  fireEvent.click(await within(main).findByText('Paper Lanterns — audio', { exact: true }))
  const dialog = await screen.findByRole('dialog', { name: 'Paper Lanterns — audio' })
  fireEvent.click(within(dialog).getByRole('button', { name: en.calendar.openWork }))
  await screen.findByRole('heading', { level: 1, name: /^Paper Lanterns/ })
  await settled(client)
  return client
}

/** Two of the card's tabs, there and back twice: four moves. */
function walkTabs() {
  const tabs = within(screen.getByRole('navigation', { name: en.card.tabs })).getAllByRole('link')
  const [first, second] = tabs.slice(1, 3)
  for (const tab of [first, second, first, second]) fireEvent.click(tab!)
  expect(second).toHaveAttribute('aria-current', 'page')
}

describe('a work opened from the calendar', () => {
  it('names the calendar as the way back, in the card, the trail and the rail', async () => {
    await openedFromTheCalendar()

    expect(backTo(en.nav.calendar)).toBeVisible()
    expect(within(trail()).getByRole('link', { name: en.nav.calendar })).toBeVisible()
    expect(within(rail()).getByRole('link', { name: en.nav.calendar })).toHaveAttribute(
      'aria-current',
      'page',
    )
    expect(within(rail()).getByRole('link', { name: en.nav.catalogue })).not.toHaveAttribute(
      'aria-current',
    )
  })

  it('goes back to the calendar as it was left, past every tab walked', async () => {
    const client = await openedFromTheCalendar()
    walkTabs()
    // The tabs walked are still the way back to the calendar.
    expect(backTo(en.nav.calendar)).toBeVisible()

    fireEvent.click(backTo(en.nav.calendar))
    await settled(client)
    expect(await screen.findByRole('textbox', { name: en.calendar.queueSearch })).toHaveValue(
      'lantern',
    )
  })

  it('is left by one press of Alt+Left, however many tabs were walked', async () => {
    const client = await openedFromTheCalendar()
    walkTabs()

    fireEvent.keyDown(document.body, { key: 'ArrowLeft', code: 'ArrowLeft', altKey: true })
    await settled(client)
    expect(await screen.findByRole('textbox', { name: en.calendar.queueSearch })).toBeVisible()
  })

  it("is left by the mouse's back button, and come back to by its forward one", async () => {
    const client = await openedFromTheCalendar()

    fireEvent.mouseUp(window, { button: 3 })
    await settled(client)
    expect(await screen.findByRole('textbox', { name: en.calendar.queueSearch })).toBeVisible()

    fireEvent.mouseUp(window, { button: 4 })
    expect(await screen.findByRole('heading', { level: 1, name: /^Paper Lanterns/ })).toBeVisible()
  })
})

describe('a work opened from nowhere in particular', () => {
  it('leads to the catalogue, and the rail says so', async () => {
    const { client } = renderApp(`/works/${IDS.song}`)
    await settled(client)
    await screen.findByRole('heading', { level: 1 })

    expect(backTo(en.nav.catalogue)).toBeVisible()
    expect(within(rail()).getByRole('link', { name: en.nav.catalogue })).toHaveAttribute(
      'aria-current',
      'page',
    )
  })
})

describe('the catalogue come back to', () => {
  it('stands where it was scrolled to, the row the work was opened by marked', async () => {
    const { client } = renderApp('/catalogue')
    await settled(client)
    const box = screen.getByRole('group', { name: en.nav.catalogue })
    box.scrollTop = 420
    fireEvent.scroll(box)

    const row = (await screen.findByText('Paper Lanterns', { exact: true })).closest('tr')!
    fireEvent.click(row)
    await screen.findByRole('heading', { level: 1, name: /^Paper Lanterns/ })
    fireEvent.click(backTo(en.nav.catalogue))
    await settled(client)

    const again = screen.getByRole('group', { name: en.nav.catalogue })
    await vi.waitFor(() => expect(again.scrollTop).toBe(420))
    const marked = (await screen.findByText('Paper Lanterns', { exact: true })).closest('tr')!
    await vi.waitFor(() => expect(marked).toHaveAttribute('data-left'))
    expect(screen.getAllByRole('row').filter((one) => one.hasAttribute('data-left'))).toHaveLength(
      1,
    )
  })
})
