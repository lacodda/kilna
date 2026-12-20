import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Release } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The slot's month (v0.246): which days are taken and by what, seen from the
 * card of the work the day is picked for. The clip of "Paper Lanterns" is
 * open; its audio release stands on a day of its own.
 */

let backend: Backend
let workspace: Studio

/** The day the audio release stands on, and one of the same month beside it. */
const TAKEN = '2026-09-17'
const FREE = '2026-09-18'
const CLOSED = '2026-09-19'

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  workspace.releases.find((r) => r.id === IDS.audioRelease)!.scheduled_at = TAKEN
  workspace.releases.find((r) => r.id === IDS.youtube)!.scheduled_at = '2026-09-10'
  backend = mockBackend({
    ...answersFor(workspace),
    schedule_release: ({ id, slot }) => {
      const release = workspace.releases.find((r) => r.id === id)!
      release.scheduled_at = slot as string
      return { release: release satisfies Release }
    },
    update_release: ({ id, patch }) => {
      const release = workspace.releases.find((r) => r.id === id)!
      Object.assign(release, patch)
      return release satisfies Release
    },
    preview_schedule: () => ({ verdict: 'empty', holder_title: null, repeats: [], closed: null }),
    preview_day: () => ({ verdict: 'empty', holder_title: null, repeats: [], closed: null }),
    list_time_off: () => [
      { id: 'off', label: 'Studio closed', starts_on: CLOSED, ends_on: CLOSED, created_at: NOW },
    ],
    work_plans: () => [
      {
        id: 'plan-harbour',
        work_id: IDS.draft,
        scheduled_at: '2026-09-22',
        note: null,
        created_at: NOW,
        updated_at: NOW,
      },
    ],
  })
})

afterEach(() => {
  vi.useRealTimers()
})

/** The clip's card with the month under its slot date open. */
async function opened() {
  const { client } = renderApp(`/works/${IDS.video}`)
  await settled(client)
  const main = await screen.findByRole('main')
  const field = await within(main).findByRole('button', { name: en.calendar.slotDate })
  fireEvent.click(field)
  const grid = await screen.findByRole('grid', { name: en.calendar.slotDate })
  await settled(client)
  return { client, grid }
}

const day = (grid: HTMLElement, date: string) =>
  grid.querySelector<HTMLElement>(`[data-day="${date}"]`)!
const foot = () => document.querySelector<HTMLElement>('[data-day-holds]')!

describe('the month a slot is picked in', () => {
  it('shows what stands on each day, and leaves out the release being placed', async () => {
    const { grid } = await opened()

    const title = workspace.works.find((w) => w.id === IDS.audio)!.title
    expect(day(grid, TAKEN)).toHaveAccessibleName(`Thu, Sep 17, ${title}`)
    expect(day(grid, TAKEN)).toHaveAttribute('data-taken')
    // A work's plan takes its day as a booking does.
    const planned = workspace.works.find((w) => w.id === IDS.draft)!.title
    expect(day(grid, '2026-09-22')).toHaveAccessibleName(`Tue, Sep 22, ${planned}`)
    expect(day(grid, FREE)).toHaveAccessibleName('Fri, Sep 18')
    expect(day(grid, CLOSED)).toHaveAccessibleName('Sat, Sep 19, Studio closed')
    // Its own day, chosen and held by nobody else.
    expect(day(grid, '2026-09-10')).toHaveAccessibleName('Thu, Sep 10')
    expect(day(grid, '2026-09-10').closest('[role="gridcell"]')).toHaveAttribute(
      'aria-selected',
      'true',
    )
  })

  it('says in words what the day under the pointer holds', async () => {
    const { grid } = await opened()
    expect(foot()).toHaveTextContent(en.slots.free)

    fireEvent.pointerEnter(day(grid, TAKEN).closest('[role="gridcell"]')!)
    expect(foot()).toHaveTextContent(workspace.works.find((w) => w.id === IDS.audio)!.title)
    fireEvent.pointerEnter(day(grid, '2026-09-22').closest('[role="gridcell"]')!)
    expect(foot()).toHaveTextContent(en.slots.planned)
    fireEvent.pointerLeave(grid)
    expect(foot()).toHaveTextContent(en.slots.free)
  })

  it('opens on the chosen day, walks by the arrows and turns the month with them', async () => {
    const { grid } = await opened()
    await waitFor(() => expect(day(grid, '2026-09-10')).toHaveFocus())

    fireEvent.keyDown(day(grid, '2026-09-10'), { key: 'ArrowDown' })
    expect(day(grid, TAKEN)).toHaveFocus()
    expect(foot()).toHaveTextContent(workspace.works.find((w) => w.id === IDS.audio)!.title)
    fireEvent.keyDown(day(grid, TAKEN), { key: 'PageDown' })
    expect(day(grid, '2026-10-17')).toHaveFocus()
    // One stop for Tab in the whole month.
    expect(grid.querySelectorAll('[tabindex="0"]')).toHaveLength(1)
  })

  it('books the day pressed, and closes', async () => {
    const { client, grid } = await opened()
    await act(async () => {
      fireEvent.click(day(grid, FREE))
    })
    await settled(client)

    expect(screen.queryByRole('grid', { name: en.calendar.slotDate })).toBeNull()
    expect(backend.argsOf('update_release')).toEqual([
      { id: IDS.youtube, patch: { scheduled_at: FREE } },
    ])
  })
})
