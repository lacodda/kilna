import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Space } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Any month of the calendar (v0.236): two presses in the heading, the keys,
 * the agenda read from today, and the same month in the next space.
 */

let backend: Backend
let open: string

beforeEach(() => {
  sessionStorage.clear()
  localStorage.removeItem('kilna.calendar.view')
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const answers = answersFor(studio())
  const [first] = (answers.list_spaces as () => Space[])()
  const second = { ...first!, id: 'space-2', name: 'Second channel', path: '/spaces/second' }
  open = first!.id
  const spaces = () => [first!, second].map((space) => ({ ...space, open: space.id === open }))
  const current = () => ({
    space: spaces().find((space) => space.open)!,
    held_by: null,
    portable: false,
    link_scheme: 'kilna',
  })
  backend = mockBackend({
    ...answers,
    list_spaces: spaces,
    current_space: current,
    open_space: ({ id }) => {
      open = id as string
      return current()
    },
  })
})

afterEach(() => {
  localStorage.removeItem('kilna.calendar.view')
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const month = () => screen.getByRole('heading', { level: 1 }).textContent
const press = async (element: HTMLElement) => act(async () => void fireEvent.click(element))
const key = async (name: string, target: Element = document.body) =>
  act(async () => void fireEvent.keyDown(target, { key: name, code: name }))

/** The picker, opened from the heading. */
async function openPicker() {
  await press(within(screen.getByRole('heading', { level: 1 })).getByRole('button'))
  return screen.findByRole('dialog')
}

describe('the month in the heading', () => {
  it('goes to a month years away in two presses, and says what each holds', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    expect(month()).toBe('September 2026')

    const picker = await openPicker()
    expect(
      within(picker).getByRole('button', { name: /^September 2026, \d+ releases?$/ }),
    ).toHaveAttribute('aria-pressed', 'true')
    await press(within(picker).getByRole('button', { name: '2024' }))
    await press(within(picker).getByRole('button', { name: 'March 2024' }))

    expect(month()).toBe('March 2024')
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('walks the months by the arrows, on into the next year', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    const picker = await openPicker()
    const at = () =>
      within(picker)
        .getAllByRole('button')
        .find((one) => one.tabIndex === 0 && one.dataset.month !== undefined)!
    for (const name of ['ArrowDown', 'ArrowRight', 'PageDown']) await key(name, at())
    // September 2026, a row of four down, one on, a year on.
    expect(at()).toHaveAccessibleName('February 2028')
    expect(at()).toHaveFocus()
  })
})

describe('the keys of the calendar', () => {
  it('turn the month and come back to today, and leave the agenda to scroll', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    await key('PageDown')
    await key('PageDown')
    expect(month()).toBe('November 2026')
    await key('PageUp')
    expect(month()).toBe('October 2026')
    await key('Home')
    expect(month()).toBe('September 2026')

    await press(screen.getByRole('radio', { name: en.calendar.view.agenda }))
    await key('PageDown')
    expect(month()).toBe('September 2026')
  })
})

describe('the agenda', () => {
  it('is read from today, and from its top in any other month', async () => {
    localStorage.setItem('kilna.calendar.view', 'agenda')
    // Nothing is laid out here: today's heading is said to stand 900 px down
    // a box that stands at the window's top.
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: Element,
    ) {
      const top = (this as HTMLElement).dataset.day === '2026-09-15' ? 900 : 0
      return { top, bottom: top, left: 0, right: 0, width: 0, height: 0, x: 0, y: top } as DOMRect
    })
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const box = () => {
      const list = container.querySelector<HTMLElement>('[data-list="calendar"]')!
      return [...list.querySelectorAll<HTMLElement>('*')].find((one) => one.scrollTop > 0)
    }
    expect(box()?.scrollTop).toBe(892)

    await press(screen.getByRole('button', { name: en.calendar.nextMonth }))
    await settled(client)
    expect(box()).toBeUndefined()

    await press(screen.getByRole('button', { name: en.calendar.today }))
    await settled(client)
    expect(box()?.scrollTop).toBe(892)
  })
})

describe('another space', () => {
  const change = async (client: Parameters<typeof settled>[0]) => {
    await act(
      async () => void fireEvent.keyDown(document.body, { key: 'k', code: 'KeyK', ctrlKey: true }),
    )
    const palette = within(await screen.findByRole('dialog')).getByRole('combobox')
    await act(async () => void fireEvent.change(palette, { target: { value: 'Second channel' } }))
    await press(
      await screen.findByRole('option', {
        name: new RegExp(en.spaces.goTo.replace('{{name}}', 'Second channel')),
      }),
    )
    await settled(client)
    expect(backend.argsOf('open_space')).toEqual([{ id: 'space-2' }])
  }

  it('opens on the calendar the window is on, at its month', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    await key('PageDown')
    await change(client)
    expect(month()).toBe('October 2026')
  })

  it('opens a list rather than a work the next space has not got, its filters down', async () => {
    const { client } = renderApp('/catalogue')
    await settled(client)
    const main = await screen.findByRole('main')
    const box = () => screen.getByRole('textbox', { name: en.works.search })
    await act(async () => void fireEvent.change(box(), { target: { value: 'Harbour' } }))
    await settled(client)
    await press(within(main).getByText('Harbour Lights', { exact: true }))
    await settled(client)
    expect(screen.queryByRole('textbox', { name: en.works.search })).toBeNull()

    await change(client)
    expect(box()).toHaveValue('')
  })
})
