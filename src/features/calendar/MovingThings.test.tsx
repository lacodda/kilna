import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Release } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What is carried over the days: a planned slot as a release is, a day that has
 * passed asks first, and the week draws what stands on it whole (v0.237).
 */

let backend: Backend
let workspace: Studio

const SLOT = {
  id: 'plan-harbour',
  work_id: IDS.draft,
  scheduled_at: '2026-09-22',
  note: null,
  created_at: NOW,
  updated_at: NOW,
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    schedule_release: ({ id, slot }) => {
      const release = workspace.releases.find((r) => r.id === id)!
      return { release: { ...release, scheduled_at: slot as string } satisfies Release }
    },
    preview_schedule: () => ({ verdict: 'empty', holder_title: null, repeats: [], closed: null }),
    preview_day: () => ({ verdict: 'empty', holder_title: null, repeats: [], closed: null }),
    work_plans: () => [SLOT],
    update_work_plan: ({ patch }) => ({ ...SLOT, ...(patch as object) }),
    delete_work_plan: () => null,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
  Reflect.deleteProperty(document, 'elementFromPoint')
})

/** Open the calendar, pick up the chip called `title` and let it go over what
 *  `selector` finds. jsdom lays nothing out, so where it landed is given. */
async function carry(title: string, selector: string) {
  const { client, container } = renderApp('/calendar')
  await settled(client)
  const main = await screen.findByRole('main')
  const chip = await within(main).findByText(title, { exact: true })
  const target = container.querySelector(selector)
  expect(target, `the screen shows ${selector}`).not.toBeNull()
  Object.defineProperty(document, 'elementFromPoint', { value: () => target, configurable: true })

  fireEvent.pointerDown(chip, { button: 0, clientX: 10, clientY: 10 })
  await act(async () => {
    fireEvent.pointerMove(window, { clientX: 60, clientY: 60 })
    fireEvent.pointerUp(window, { clientX: 60, clientY: 60 })
  })
  await settled(client)
  return { client, container }
}

describe('a planned slot', () => {
  it('is carried to another day as a release is', async () => {
    await carry('Harbour Lights', '[data-day="2026-09-24"]')
    expect(backend.argsOf('update_work_plan')).toEqual([
      { id: SLOT.id, patch: { scheduled_at: '2026-09-24' } },
    ])
    expect(backend.argsOf('schedule_release')).toEqual([])
    expect(await screen.findByText('“Harbour Lights” moved to Sep 24')).toBeInTheDocument()
  })

  it('comes off the calendar over the queue', async () => {
    await carry('Harbour Lights', '[data-queue-drop]')
    expect(backend.argsOf('delete_work_plan')).toEqual([{ id: SLOT.id }])
  })

  it('is not written again on the day it came from', async () => {
    await carry('Harbour Lights', '[data-day="2026-09-22"]')
    expect(backend.argsOf('update_work_plan')).toEqual([])
  })
})

describe('a day that has passed', () => {
  const AUDIO = 'Paper Lanterns — audio'
  const PAST = '[data-day="2026-09-03"]'

  it('asks before anything is put on it, and puts nothing when told not to', async () => {
    await carry(AUDIO, PAST)
    const question = await screen.findByRole('alertdialog')
    expect(question).toHaveTextContent('Sep 3')
    expect(question).toHaveTextContent(AUDIO)
    expect(backend.argsOf('schedule_release')).toEqual([])

    fireEvent.click(within(question).getByRole('button', { name: en.dialog.cancel }))
    expect(backend.argsOf('schedule_release')).toEqual([])
  })

  it('takes it as planned when that is what was meant', async () => {
    const { client } = await carry(AUDIO, PAST)
    const question = await screen.findByRole('alertdialog')
    fireEvent.click(within(question).getByRole('button', { name: en.pastDay.place }))
    await settled(client)
    expect(backend.argsOf('schedule_release')).toEqual([
      { id: IDS.audioRelease, slot: '2026-09-03' },
    ])
    expect(screen.queryByRole('dialog', { name: en.calendar.markReleased })).toBeNull()
  })

  it('takes it as out, and asks for the day and the link on that day', async () => {
    const { client } = await carry(AUDIO, PAST)
    const question = await screen.findByRole('alertdialog')
    fireEvent.click(within(question).getByRole('button', { name: en.pastDay.out }))
    await settled(client)
    expect(backend.argsOf('schedule_release')).toEqual([
      { id: IDS.audioRelease, slot: '2026-09-03' },
    ])
    const mark = await screen.findByRole('dialog', { name: en.calendar.markReleased })
    expect(within(mark).getByRole('button', { name: en.releases.wentOutOn })).toHaveTextContent(
      'Sep 3',
    )
  })

  it('does not offer a slot as out: it is no release', async () => {
    await carry('Harbour Lights', PAST)
    const question = await screen.findByRole('alertdialog')
    expect(within(question).queryByRole('button', { name: en.pastDay.out })).toBeNull()
    expect(within(question).getByRole('button', { name: en.pastDay.place })).toBeInTheDocument()
  })
})

describe('the week', () => {
  it('draws a release as a card: its hour, and its name whole', async () => {
    const clip = workspace.releases.find((one) => one.id === IDS.youtube)!
    clip.scheduled_at = '2026-09-16'
    workspace.releases.find((one) => one.id === IDS.audioRelease)!.scheduled_at = '2026-09-16'
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(within(main).getByRole('radio', { name: en.calendar.view.week }))
    await settled(client)

    const day = container.querySelector<HTMLElement>('[data-day="2026-09-16"]')!
    // In one piece, though two titles of the day begin alike: the card has the
    // lines to say them.
    expect(await within(day).findByText('Paper Lanterns — audio')).toBeVisible()
    expect(within(day).getByText('Paper Lanterns (clip)')).toBeVisible()
  })
})
