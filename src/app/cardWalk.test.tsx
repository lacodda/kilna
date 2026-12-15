import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A card walked through the list it was opened from, and the next work of a
 * kind opened as the last was left (v0.196, ADR 0116).
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  mockBackend(answersFor(studio()))
})

afterEach(() => {
  vi.useRealTimers()
})

/** The open card's name, once the card has drawn it. */
const heading = async () => (await screen.findByRole('heading', { level: 1 })).textContent ?? ''
const neighbours = (place: string) =>
  screen.queryByRole('group', { name: en.card.neighbours.label.replace('{{place}}', place) })
const backTo = (place: string) =>
  screen.getByRole('link', { name: en.nav.backTo.replace('{{place}}', place) })
const stripTabs = () =>
  within(screen.getByRole('navigation', { name: en.card.tabs })).getAllByRole('link')

/** The catalogue, with a work opened from its row. */
async function openedFromTheCatalogue(title: string) {
  const { client } = renderApp('/catalogue')
  await settled(client)
  fireEvent.click((await screen.findByText(title, { exact: true })).closest('tr')!)
  await screen.findByRole('heading', { level: 1, name: new RegExp(`^${title}`) })
  await settled(client)
  return client
}

describe('the works either side of a card', () => {
  it("walks the catalogue's rows, and back finds the row the walk stopped on", async () => {
    const client = await openedFromTheCatalogue('Paper Lanterns')
    const group = neighbours(en.nav.catalogue)
    expect(group).not.toBeNull()
    const where = within(group!).getByText(/^\d+ of \d+$/).textContent
    const first = await heading()

    // One way or the other, whichever the first row has.
    const next = within(group!).getByRole('button', { name: en.card.neighbours.next })
    const step =
      next.hasAttribute('disabled') || next.getAttribute('aria-disabled') === 'true'
        ? within(group!).getByRole('button', { name: en.card.neighbours.previous })
        : next
    fireEvent.click(step)
    await settled(client)
    await vi.waitFor(async () => expect(await heading()).not.toBe(first))
    const second = await heading()
    expect(second).not.toBe(first)
    expect(within(neighbours(en.nav.catalogue)!).getByText(/^\d+ of \d+$/).textContent).not.toBe(
      where,
    )
    // The walk is made in place: the way back is still the catalogue.
    expect(backTo(en.nav.catalogue)).toBeVisible()

    fireEvent.keyDown(document.body, { key: 'ArrowLeft', code: 'ArrowLeft', altKey: true })
    await settled(client)
    const title = second.replace(/\s+$/, '')
    const row = (await screen.findByText(title, { exact: false })).closest('tr')!
    await vi.waitFor(() => expect(row).toHaveAttribute('data-left'))
    expect(screen.getAllByRole('row').filter((one) => one.hasAttribute('data-left'))).toHaveLength(
      1,
    )
  })

  it('steps by Alt+PageDown and Alt+PageUp, from inside a field too', async () => {
    const client = await openedFromTheCatalogue('Paper Lanterns')
    const position = async () => {
      await screen.findByRole('heading', { level: 1 })
      const group = await vi.waitFor(() => {
        const found = neighbours(en.nav.catalogue)
        if (found === null) throw new Error('no neighbours yet')
        return found
      })
      return Number(
        within(group)
          .getByText(/^\d+ of \d+$/)
          .textContent?.split(' ')[0],
      )
    }
    const at = await position()
    const code = at === 1 ? 'PageDown' : 'PageUp'
    fireEvent.keyDown(document.body, { key: code, code, altKey: true })
    await settled(client)
    await vi.waitFor(async () => expect(await position()).toBe(at === 1 ? 2 : at - 1))

    const back = code === 'PageDown' ? 'PageUp' : 'PageDown'
    fireEvent.keyDown(document.body, { key: back, code: back, altKey: true })
    await settled(client)
    await vi.waitFor(async () => expect(await position()).toBe(at))
  })

  it('says nothing of neighbours for a work come to from nowhere', async () => {
    const { client } = renderApp(`/works/${IDS.song}`)
    await settled(client)
    await screen.findByRole('heading', { level: 1 })
    expect(screen.queryByRole('button', { name: en.card.neighbours.next })).toBeNull()
  })
})

describe('the next work of a kind', () => {
  it('opens on the tab the last one was left on, from wherever it is opened', async () => {
    const client = await openedFromTheCatalogue('Paper Lanterns')
    const tab = stripTabs()[2]!
    // The tab's own word, not its count: the next work holds other numbers.
    const name = tab.getAttribute('href')?.split('/').pop()
    fireEvent.click(tab)
    await settled(client)

    fireEvent.click(backTo(en.nav.catalogue))
    await settled(client)
    fireEvent.click((await screen.findByText('Harbour Lights', { exact: true })).closest('tr')!)
    await screen.findByRole('heading', { level: 1, name: /^Harbour Lights/ })
    await settled(client)

    const current = stripTabs().find((one) => one.getAttribute('aria-current') === 'page')
    expect(current?.getAttribute('href')?.split('/').pop()).toBe(name)
  })

  it('keeps the lane of the Versions tab for the next song', async () => {
    const client = await openedFromTheCatalogue('Paper Lanterns')
    const versions = stripTabs().find((one) => one.getAttribute('href')?.endsWith('/versions'))!
    fireEvent.click(versions)
    await settled(client)
    // The screen's own main, asked for each time: the catalogue between the
    // two songs is another screen, and the first one's is gone with it.
    const lanes = () =>
      within(screen.getByRole('main')).getByRole('group', { name: en.versions.lanes })
    fireEvent.click(within(await vi.waitFor(lanes)).getByRole('button', { name: /^Style prompt/ }))

    fireEvent.click(backTo(en.nav.catalogue))
    await settled(client)
    fireEvent.click((await screen.findByText('Harbour Lights', { exact: true })).closest('tr')!)
    await screen.findByRole('heading', { level: 1, name: /^Harbour Lights/ })
    await settled(client)
    // Its own versions, not the last song's still standing while they load.
    await vi.waitFor(() =>
      expect(within(lanes()).getByRole('button', { name: /^Lyrics/ })).toHaveTextContent('1'),
    )
    await vi.waitFor(() =>
      expect(within(lanes()).getByRole('button', { name: /^Style prompt/ })).toHaveAttribute(
        'aria-pressed',
        'true',
      ),
    )
  })
})

describe('a text left in edit', () => {
  it('opens the next song in edit as well', async () => {
    const client = await openedFromTheCatalogue('Paper Lanterns')
    fireEvent.click(stripTabs().find((one) => one.getAttribute('href')?.endsWith('/versions'))!)
    await settled(client)
    const main = () => screen.getByRole('main')
    fireEvent.click(await within(main()).findByRole('button', { name: en.versions.edit }))
    expect(await screen.findByRole('textbox', { name: en.versions.edit })).toBeInTheDocument()

    fireEvent.click(backTo(en.nav.catalogue))
    await settled(client)
    fireEvent.click((await screen.findByText('Harbour Lights', { exact: true })).closest('tr')!)
    await screen.findByRole('heading', { level: 1, name: /^Harbour Lights/ })
    await settled(client)
    expect(await screen.findByRole('textbox', { name: en.versions.edit })).toBeInTheDocument()
  })
})

describe('the header of a card read down', () => {
  it('folds its cover and chips while the tab is scrolled, and opens at the top', async () => {
    const { client, container } = renderApp(`/works/${IDS.song}/overview`)
    await settled(client)
    await screen.findByRole('heading', { level: 1 })
    const body = container.querySelector<HTMLElement>('[data-tab-body]')!
    const box = body.querySelector<HTMLElement>('div') ?? body
    Object.defineProperty(box, 'scrollHeight', { value: 2_000, configurable: true })
    Object.defineProperty(box, 'clientHeight', { value: 500, configurable: true })
    const folded = () => container.querySelector('header [data-folded]') !== null

    expect(folded()).toBe(false)
    box.scrollTop = 300
    fireEvent.scroll(box)
    expect(folded()).toBe(true)
    // The name and the tabs stand.
    expect(screen.getByRole('heading', { level: 1 })).toBeVisible()
    expect(screen.getByRole('navigation', { name: en.card.tabs })).toBeVisible()

    box.scrollTop = 0
    fireEvent.scroll(box)
    expect(folded()).toBe(false)
  })

  it('opens folded over a text, and comes back by its own button, not the top (v0.199)', async () => {
    const { client, container } = renderApp(`/works/${IDS.song}/versions`)
    await settled(client)
    await screen.findByRole('heading', { level: 1 })
    const folded = () => container.querySelector('header [data-folded]') !== null
    expect(folded()).toBe(true)

    // A text is at its top every time it opens: the top is no reason to
    // bring the header back.
    const box = container.querySelector<HTMLElement>('[data-tab-body] div')!
    box.scrollTop = 0
    fireEvent.scroll(box)
    expect(folded()).toBe(true)

    fireEvent.click(screen.getByRole('button', { name: en.card.showDetails }))
    expect(folded()).toBe(false)
    expect(screen.queryByRole('button', { name: en.card.showDetails })).toBeNull()

    // Another tab opens as tabs open: unfolded.
    fireEvent.click(
      within(screen.getByRole('navigation', { name: en.card.tabs })).getByRole('link', {
        name: /^Overview/,
      }),
    )
    await settled(client)
    expect(folded()).toBe(false)
  })

  it('stays open over a tab too short to read down', async () => {
    const { client, container } = renderApp(`/works/${IDS.song}/overview`)
    await settled(client)
    await screen.findByRole('heading', { level: 1 })
    const box = container.querySelector<HTMLElement>('[data-tab-body] div')!
    Object.defineProperty(box, 'scrollHeight', { value: 620, configurable: true })
    Object.defineProperty(box, 'clientHeight', { value: 500, configurable: true })
    box.scrollTop = 100
    fireEvent.scroll(box)
    expect(container.querySelector('header [data-folded]')).toBeNull()
  })
})
