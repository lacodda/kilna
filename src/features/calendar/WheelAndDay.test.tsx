import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Release } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The wheel over the calendar, and a day given to the release a work already
 * has (v1.0).
 */

const KEYS = ['kilna.calendar.view', 'kilna.calendar.scroll']

let backend: Backend
let workspace: Studio

beforeEach(() => {
  sessionStorage.clear()
  KEYS.forEach((key) => localStorage.removeItem(key))
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    preview_schedule: () => ({ verdict: 'empty', holder_title: null, repeats: [], closed: null }),
    schedule_release: ({ id, slot }) => {
      const release = workspace.releases.find((r) => r.id === id)!
      return { release: { ...release, scheduled_at: slot as string } satisfies Release }
    },
  })
})

afterEach(() => {
  KEYS.forEach((key) => localStorage.removeItem(key))
  vi.useRealTimers()
})

const month = () => screen.getByRole('heading', { level: 1 }).textContent
const grid = () => screen.getByRole('grid')
const firstDay = () => grid().querySelector<HTMLElement>('[data-day]')!.dataset.day

/** A notch of the wheel, `at` milliseconds into the page's life. */
const wheel = async (at: number, by: number, extra: WheelEventInit = {}) =>
  act(async () => {
    const event = new WheelEvent('wheel', { bubbles: true, deltaY: by, ...extra })
    Object.defineProperty(event, 'timeStamp', { value: at })
    grid().querySelector('[data-day]')!.dispatchEvent(event)
  })

describe('the wheel over the month', () => {
  it('turns one month at a time, and does not run on with the tail of a swipe', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    expect(month()).toBe('September 2026')

    await wheel(1000, 100)
    expect(month()).toBe('October 2026')
    for (const at of [1020, 1040, 1060]) await wheel(at, 100)
    expect(month()).toBe('October 2026')

    await wheel(2000, -100)
    expect(month()).toBe('September 2026')
    // A zoom is not a turn, nor is a finger resting on a touchpad.
    await wheel(3000, 100, { ctrlKey: true })
    await wheel(4000, 8)
    await wheel(5000, 8)
    expect(month()).toBe('September 2026')
  })

  it('slides the weeks by one where it is set to, the heading following', async () => {
    localStorage.setItem('kilna.calendar.scroll', 'ribbon')
    const { client } = renderApp('/calendar')
    await settled(client)
    expect(firstDay()).toBe('2026-08-31')
    expect(month()).toBe('September 2026')

    await wheel(1000, 100)
    expect(firstDay()).toBe('2026-09-07')
    expect(month()).toBe('September 2026')
    await wheel(2000, 100)
    expect(firstDay()).toBe('2026-09-14')
    expect(month()).toBe('October 2026')
    expect(within(grid()).getByText('October')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: en.calendar.nextMonth }))
    expect(month()).toBe('November 2026')
    expect(firstDay()).toBe('2026-10-26')
    fireEvent.click(screen.getByRole('button', { name: en.calendar.today }))
    expect(firstDay()).toBe('2026-08-31')
  })
})

describe('the plus of a day', () => {
  it('dates the release a work has waiting instead of making a second', async () => {
    const waiting = workspace.releases.find(
      (one) => one.status === 'planned' && one.scheduled_at === null,
    )!
    const title = workspace.works.find((one) => one.id === waiting.work_id)!.title
    const { client } = renderApp('/calendar')
    await settled(client)
    const day = grid().querySelector<HTMLElement>('[data-day="2026-09-24"]')!
    fireEvent.click(within(day).getByRole('button', { name: en.calendar.addOnDay }))

    const dialog = await screen.findByRole('dialog', {
      name: (name) => name.startsWith(en.calendar.fillDay.split('{{')[0]!),
    })
    // Listed before the rest, under words of its own.
    expect(within(dialog).getByText(/waiting for a day$/)).toBeInTheDocument()
    const [first] = within(dialog).getAllByRole('option')
    expect(first).toHaveTextContent(title)
    await act(async () => void fireEvent.click(first!))
    await settled(client)

    expect(backend.argsOf('create_release')).toEqual([])
    expect(backend.argsOf('schedule_release')).toEqual([{ id: waiting.id, slot: '2026-09-24' }])
    expect(dialog).not.toBeInTheDocument()
  })
})
