import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Release, RepeatFinding, RepeatMark, ShiftPlan, TimeOff } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { noScrollerInAnother } from '@/test/regions'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Taking a date goes through the contest, never through a plain edit.
 *
 * `update_release` writes a date without asking who holds it, which is right
 * for editing a booking and wrong for claiming one. v0.24 wired the calendar's
 * drag-and-drop to it and shipped a build where dragging one release onto
 * another's day left both there, the rule quietly bypassed. Until v0.77 this
 * was a Rust test reading `CalendarView.tsx` for the name of a mutation; here
 * the release is picked up and carried, and the backend says what it was
 * asked to do.
 */

let backend: Backend
let workspace: Studio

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
    unschedule_release: ({ id }) => {
      const release = workspace.releases.find((r) => r.id === id)!
      return { ...release, scheduled_at: null, status: 'planned' } satisfies Release
    },
    preview_schedule: () => ({ verdict: 'empty', holder_title: null, repeats: [], closed: null }),
    update_release: () => {
      throw new Error('a date was written without the contest')
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
  Reflect.deleteProperty(document, 'elementFromPoint')
})

/**
 * Pick up the booked release and let go of it over whatever `selector` finds.
 *
 * `elementFromPoint` is how the drag finds where it landed, and jsdom lays
 * nothing out, so the answer is given.
 */
async function carryTo(selector: string) {
  const { client, container } = renderApp('/calendar')
  await settled(client)
  const main = await screen.findByRole('main')
  const chip = await within(main).findByText('Paper Lanterns — audio', { exact: true })

  const target = container.querySelector(selector)
  expect(target, `the screen shows ${selector}`).not.toBeNull()
  Object.defineProperty(document, 'elementFromPoint', { value: () => target, configurable: true })

  fireEvent.pointerDown(chip, { button: 0, clientX: 10, clientY: 10 })
  await act(async () => {
    fireEvent.pointerMove(window, { clientX: 60, clientY: 60 })
    fireEvent.pointerUp(window, { clientX: 60, clientY: 60 })
  })
  await settled(client)
}

describe('the calendar', () => {
  it('asks which work goes out on a day in a list the wheel reaches', async () => {
    // The day's plus opens the choice of a work - the dialog every other
    // "which work" question shares. Its list stood in a scrolling column of
    // its own until v0.90.1, too short to scroll inside it, and the wheel
    // stopped on it.
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const [plus] = await within(main).findAllByRole('button', { name: en.calendar.addOnDay })
    fireEvent.click(plus!)

    const dialog = await screen.findByRole('dialog', {
      name: (name) => name.startsWith(en.calendar.fillDay.split('{{')[0]!),
    })
    await within(dialog).findByText('Harbour Lights')
    noScrollerInAnother(dialog, 'the choice of a work')
  })

  it('says what a work would repeat on the day before the plus books it', async () => {
    // The last way onto a day that said a repeat only afterwards (wish 4002):
    // the work under the highlight is asked about, for the day the dialog
    // was opened on, and nothing is written by asking.
    const repeat = {
      word: 'пульсар',
      level: 'red',
      why: 'rare',
      neighbour_id: 'w-tide',
      neighbour_title: 'Tide',
      day: '2026-09-20',
      booked: false,
      also: 0,
      kept: false,
    } satisfies RepeatFinding
    backend.answer('preview_day', () => ({
      verdict: 'empty',
      holder_title: null,
      repeats: [repeat],
      closed: null,
    }))
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const day = container.querySelector<HTMLElement>('[data-day="2026-09-24"]')!
    fireEvent.click(within(day).getByRole('button', { name: en.calendar.addOnDay }))

    const dialog = await screen.findByRole('dialog', {
      name: (name) => name.startsWith(en.calendar.fillDay.split('{{')[0]!),
    })
    const box = within(dialog).getByRole('combobox')
    fireEvent.change(box, { target: { value: 'Harbour' } })
    await within(dialog).findByText('Harbour Lights')
    // The arrow puts the highlight on the row, as the pointer would.
    fireEvent.keyDown(box, { key: 'ArrowDown' })

    // By its words: the list keeps a live region of its own in the dialog.
    const warning = await within(dialog).findByText(/пульсар/)
    expect(warning).toHaveAttribute('role', 'status')
    expect(warning).toHaveTextContent('Tide')
    expect(backend.argsOf('preview_day')).toEqual([{ workId: IDS.draft, slot: '2026-09-24' }])
    expect(backend.argsOf('create_release'), 'asking books nothing').toEqual([])
    expect(main).toBeInTheDocument()
  })

  it('writes the date before it asks what the day repeats', async () => {
    // The backend answers one question at a time: a write that waited for
    // the dry run waited for every day the chip had crossed (wish 4764).
    await carryTo('[data-day="2026-09-24"]')

    const order = backend.calls
      .map((call) => call.cmd)
      .filter((cmd) => cmd === 'schedule_release' || cmd === 'preview_schedule')
    expect(order[0]).toBe('schedule_release')
    expect(order).toContain('preview_schedule')
  })

  it('starts the week on Monday in English, and is one tab stop', async () => {
    // dowel's month follows the language's week, and English alone would
    // start it on Sunday; a release plan is read in working weeks.
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const month = within(main).getByRole('grid')
    expect(within(month).getAllByRole('columnheader')[0]).toHaveTextContent('Mon')

    // The cursor is on today: one day takes Tab, and the lines of every other
    // day are out of the order - a month of forty releases is not forty stops.
    const stops = within(month)
      .getAllByRole('gridcell')
      .filter((day) => day.tabIndex === 0)
    expect(stops.map((day) => day.dataset.day)).toEqual(['2026-09-15'])
    const line = within(month)
      .getByText('Paper Lanterns — audio', { exact: true })
      .closest('button')!
    expect(line.tabIndex).toBe(-1)
  })

  it('claims the day a release is dropped on through the contest', async () => {
    await carryTo('[data-day="2026-09-24"]')

    expect(backend.argsOf('schedule_release')).toEqual([
      { id: IDS.audioRelease, slot: '2026-09-24' },
    ])
    expect(backend.argsOf('update_release')).toEqual([])
  })

  it('writes nothing when a release is let go over the day it holds', async () => {
    // Picked up and put back: no date written, no "moved" said.
    await carryTo('[data-day="2026-09-22"]')

    expect(backend.argsOf('schedule_release')).toEqual([])
  })

  it('holds the month still while a release is held over the queue', async () => {
    // The month turns while a chip rests past its edge, and the queue stands
    // past its right edge. jsdom lays nothing out, so every pointer is past
    // it here - as the queue is in the window.
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const chip = await within(main).findByText('Paper Lanterns — audio', { exact: true })
    const queue = container.querySelector('[data-queue-drop]')!
    Object.defineProperty(document, 'elementFromPoint', { value: () => queue, configurable: true })

    fireEvent.pointerDown(chip, { button: 0, clientX: 10, clientY: 10 })
    await act(async () => {
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 })
    })
    fireEvent.pointerEnter(queue)
    // Two turns' worth of resting: without the hold, November.
    await act(() => new Promise((resolve) => setTimeout(resolve, 1_200)))
    expect(within(main).getByRole('heading', { level: 1 })).toHaveTextContent('September 2026')

    await act(async () => {
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 })
    })
    await settled(client)
    expect(backend.argsOf('unschedule_release')).toEqual([{ id: IDS.audioRelease }])
  })

  it('warns before and as a release lands on a day it repeats a song on, and lands it', async () => {
    // The guard of repeats (ADR 0054): on the 24th the audio release's song
    // would say a rare word "Tide" said on the 20th. A warning, not a refusal.
    const repeat = {
      word: 'пульсар',
      level: 'red',
      why: 'rare',
      neighbour_id: 'w-tide',
      neighbour_title: 'Tide',
      day: '2026-09-20',
      booked: false,
      also: 0,
      kept: false,
    } satisfies RepeatFinding
    backend.answer('preview_schedule', ({ slot }) => ({
      verdict: 'empty',
      holder_title: null,
      repeats: slot === '2026-09-24' ? [repeat] : [],
      closed: null,
    }))
    const warning = 'Too close: пульсар — in “Tide”, out Sep 20'
    // The log names the work the move was of; the toast says it with the day.
    backend.answer('last_undoable', () => ({
      undoable: {
        operationId: 'op-move',
        action: 'undo.release.schedule',
        params: { name: 'Paper Lanterns — audio' },
        also: 0,
        whole: false,
      },
      stoppedBy: null,
    }))

    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const chip = await within(main).findByText('Paper Lanterns — audio', { exact: true })
    const day = container.querySelector<HTMLElement>('[data-day="2026-09-24"]')!
    Object.defineProperty(document, 'elementFromPoint', { value: () => day, configurable: true })
    // The chip rests over the day while the dry run answers. jsdom lays
    // nothing out, so every pointer is past the month's edge and the month
    // would turn under a chip held long enough; a month laid out wide keeps
    // the pointer in its middle, as it is in the window.
    const wide = { left: 0, top: 0, right: 1_000, bottom: 800, width: 1_000, height: 800 }
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue({
      ...wide,
      x: 0,
      y: 0,
      toJSON: () => wide,
    })

    // Held over the day: the day says it, before anything is written.
    fireEvent.pointerDown(chip, { button: 0, clientX: 300, clientY: 300 })
    await act(async () => {
      fireEvent.pointerMove(window, { clientX: 400, clientY: 400 })
    })
    fireEvent.pointerOver(day)
    expect(await within(day).findByText(warning)).toBeInTheDocument()
    expect(backend.argsOf('schedule_release')).toEqual([])

    // Let go: it lands all the same, and the toast says what it repeats.
    await act(async () => {
      fireEvent.pointerUp(window, { clientX: 400, clientY: 400 })
    })
    await settled(client)
    expect(backend.argsOf('schedule_release')).toEqual([
      { id: IDS.audioRelease, slot: '2026-09-24' },
    ])
    // Said by the toast now - the day's line went with the chip in the air.
    expect(within(day).queryByText(warning)).toBeNull()
    expect(await screen.findByText(warning)).toBeInTheDocument()
    expect(screen.getByText('“Paper Lanterns — audio” moved to Sep 24')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.toast.undo })).toBeInTheDocument()
  })

  // Walk of 15.12 (v0.204): "Кофе с при…" stood on three releases in a row.
  it('tells apart on the month the releases whose titles begin alike', async () => {
    const clip = workspace.releases.find((one) => one.id === IDS.youtube)!
    clip.scheduled_at = '2026-09-24'
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    // What tells them apart is a part of its own, which keeps its width; the
    // start they share is what gives way - by the chip's width, not by words.
    const audio = (await within(main).findByText('— audio')).closest('button')!
    const video = within(main).getByText('(clip)').closest('button')!
    expect(audio).toHaveTextContent('Paper Lanterns — audio')
    expect(video).toHaveTextContent('Paper Lanterns (clip)')
    expect(audio.getAttribute('title')).toContain('Paper Lanterns — audio')
  })

  it("wears its song's mark on the chip and says it in the chip's card", async () => {
    backend.answer('repeat_marks', () => [
      {
        work_id: IDS.audio,
        song_id: IDS.song,
        level: 'orange',
        top: {
          word: 'кофе',
          level: 'orange',
          why: 'register',
          neighbour_id: 'w-tide',
          neighbour_title: 'Tide',
          day: '2026-08-02',
          booked: false,
          also: 0,
          kept: false,
        },
        count: 1,
      } satisfies RepeatMark,
    ])
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const chip = (await within(main).findByText('Paper Lanterns — audio', { exact: true })).closest(
      'button',
    )!

    expect(
      await within(chip).findByRole('img', {
        name: 'Said before: spent: кофе — in “Tide”, out Aug 2',
      }),
    ).toHaveAttribute('data-repeat', 'orange')
  })

  it('returns a release to the queue when it is let go over the queue', async () => {
    // Anywhere on the queue, not only its foot: a row of the list is where
    // a carried chip is most likely to be let go.
    await carryTo('[data-queue-drop] li')

    expect(backend.argsOf('unschedule_release')).toEqual([{ id: IDS.audioRelease }])
    expect(backend.argsOf('schedule_release')).toEqual([])
  })
})

/** A span of closed days, as the backend lists it. */
function span(id: string, from: string, to: string, label: string): TimeOff {
  return {
    id,
    profile_id: 'p',
    starts_on: from,
    ends_on: to,
    label,
    created_at: NOW,
    updated_at: NOW,
  }
}

describe('days and shifts (v0.96)', () => {
  it('shows a closed day by its name, and lands a release there with the closure said', async () => {
    backend.answer('list_time_off', () => [span('t1', '2026-09-24', '2026-09-25', 'Away')])
    backend.answer('preview_schedule', ({ slot }) => ({
      verdict: 'empty',
      holder_title: null,
      repeats: [],
      closed: slot === '2026-09-24' ? 'Away' : null,
    }))
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const day = container.querySelector<HTMLElement>('[data-day="2026-09-24"]')!
    expect(within(day).getByText('Away')).toBeInTheDocument()
    expect(container.querySelector('[data-day="2026-09-23"]')).not.toHaveTextContent('Away')

    const main = await screen.findByRole('main')
    const chip = await within(main).findByText('Paper Lanterns — audio', { exact: true })
    Object.defineProperty(document, 'elementFromPoint', { value: () => day, configurable: true })
    const wide = { left: 0, top: 0, right: 1_000, bottom: 800, width: 1_000, height: 800 }
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue({
      ...wide,
      x: 0,
      y: 0,
      toJSON: () => wide,
    })
    fireEvent.pointerDown(chip, { button: 0, clientX: 300, clientY: 300 })
    await act(async () => {
      fireEvent.pointerMove(window, { clientX: 400, clientY: 400 })
    })
    fireEvent.pointerOver(day)
    expect(
      await within(day).findByText(en.timeOff.landsOnClosed.replace('{{title}}', 'Away')),
    ).toBeInTheDocument()

    await act(async () => {
      fireEvent.pointerUp(window, { clientX: 400, clientY: 400 })
    })
    await settled(client)
    // Closed to the layout, not to a person.
    expect(backend.argsOf('schedule_release')).toEqual([
      { id: IDS.audioRelease, slot: '2026-09-24' },
    ])
  })

  it('draws one week of seven days, and the agenda folds the empty days', async () => {
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')

    fireEvent.click(within(main).getByRole('radio', { name: en.calendar.view.week }))
    await settled(client)
    const week = [...container.querySelectorAll<HTMLElement>('[data-day]')].map(
      (day) => day.dataset.day,
    )
    expect(week).toEqual([
      '2026-09-14',
      '2026-09-15',
      '2026-09-16',
      '2026-09-17',
      '2026-09-18',
      '2026-09-19',
      '2026-09-20',
    ])

    fireEvent.click(within(main).getByRole('radio', { name: en.calendar.view.agenda }))
    await settled(client)
    // Today and the 22nd, which holds the audio, are days of their own; the
    // rest of September folds into the lines between them.
    const days = [...container.querySelectorAll<HTMLElement>('[data-day]')].map(
      (day) => day.dataset.day,
    )
    expect(days).toEqual(['2026-09-15', '2026-09-22'])
    expect(within(main).getByText(/14 days with nothing planned/)).toBeInTheDocument()
  })

  it('books a work from the pane on the day it is carried to', async () => {
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(within(main).getByRole('radio', { name: /^Works/ }))
    const row = await within(main).findByText('Paper Lanterns (short)')

    const day = container.querySelector('[data-day="2026-09-25"]')
    Object.defineProperty(document, 'elementFromPoint', { value: () => day, configurable: true })
    fireEvent.pointerDown(row, { button: 0, clientX: 10, clientY: 10 })
    await act(async () => {
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 })
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 })
    })
    await settled(client)

    // A release of its first door, already holding the day.
    expect(backend.argsOf('create_release')).toEqual([
      { release: { work_id: IDS.short, kind: 'short', scheduled_at: '2026-09-25' } },
    ])
  })

  it('lists a song with nothing made from it and plans it on the day it is carried to', async () => {
    backend.answer('plan_work', ({ plan }) => ({
      id: 'plan-1',
      note: null,
      created_at: '2026-09-15T10:00:00Z',
      updated_at: '2026-09-15T10:00:00Z',
      ...(plan as { work_id: string; scheduled_at: string }),
    }))
    const { client, container } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(within(main).getByRole('radio', { name: /^Works/ }))
    // A song goes out only as what is made from it (v0.150.1): the draft
    // nothing was made from waits here; the one whose audio is booked, and
    // the experiment, do not.
    const row = await within(main).findByText('Harbour Lights')
    const list = row.closest('ul')!
    expect(within(list).queryByText('Paper Lanterns')).toBeNull()
    expect(within(list).queryByText('Breaks under guitars')).toBeNull()

    const day = container.querySelector('[data-day="2026-09-25"]')
    Object.defineProperty(document, 'elementFromPoint', { value: () => day, configurable: true })
    fireEvent.pointerDown(row, { button: 0, clientX: 10, clientY: 10 })
    await act(async () => {
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 })
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 })
    })
    await settled(client)

    // Planned on the day, not booked: nothing goes out as the song itself.
    expect(backend.argsOf('plan_work')).toEqual([
      { plan: { work_id: IDS.draft, scheduled_at: '2026-09-25' } },
    ])
    expect(backend.argsOf('create_release')).toEqual([])
  })

  it('shows a shift on the month before it books exactly what it showed', async () => {
    const plan = {
      moves: [{ release_id: IDS.audioRelease, from: '2026-09-22', to: '2026-09-29' }],
      kept: [],
      closed: [],
    } satisfies ShiftPlan
    backend.answer('plan_shift', () => plan)
    backend.answer('apply_shift', () => 1)
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')

    fireEvent.click(within(main).getByRole('button', { name: en.calendar.more }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.shift.menu }))
    const dialog = await screen.findByRole('dialog', { name: en.shift.title })
    fireEvent.click(within(dialog).getByRole('button', { name: en.shift.preview }))
    await settled(client)

    expect(backend.argsOf('plan_shift')).toEqual([
      { from: '2026-09-15', days: 7, today: '2026-09-15' },
    ])
    // Nothing moved yet: the bar asks, and the release is a ghost on the 29th.
    expect(backend.argsOf('apply_shift')).toEqual([])
    expect(await within(main).findByText(/1 release from .* would move 7 days later/)).toBeVisible()

    fireEvent.click(within(main).getByRole('button', { name: en.shift.apply }))
    await settled(client)
    expect(backend.argsOf('apply_shift')).toEqual([{ moves: plan.moves }])
  })

  it('keeps every date of the month on screen in one gesture', async () => {
    backend.answer('pin_range', () => 1)
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')

    fireEvent.click(within(main).getByRole('button', { name: en.calendar.more }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.calendar.pinMonth }))
    await settled(client)

    // The month's own days, never the neighbours that fill its weeks.
    expect(backend.argsOf('pin_range')).toEqual([
      { from: '2026-09-01', to: '2026-09-30', pinned: true },
    ])
  })

  it('draws a plan read from a CSV file as the layout does, says what was left out, and books it', async () => {
    backend.answer('plugin:dialog|open', () => 'C:/plans/november.csv')
    backend.answer('read_plan_import', () => ({
      placements: [{ release_id: IDS.audioRelease, date: '2026-10-06' }],
      problems: [{ line: 3, text: '2026-10-07,Nobody,youtube', reason: 'noWork' }],
    }))
    backend.answer('apply_layout', () => 1)
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')

    fireEvent.click(within(main).getByRole('button', { name: en.calendar.more }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.calendar.files.importPlan }))

    expect(await within(main).findByText(/1 release would land/)).toBeVisible()
    expect(backend.argsOf('read_plan_import')).toEqual([{ path: 'C:/plans/november.csv' }])
    expect(within(main).getByText(en.calendar.files.reason.noWork)).toBeInTheDocument()
    expect(backend.argsOf('apply_layout'), 'nothing is booked yet').toEqual([])

    fireEvent.click(within(main).getByRole('button', { name: en.calendar.layoutApply }))
    await settled(client)
    expect(backend.argsOf('apply_layout')).toEqual([
      { placements: [{ release_id: IDS.audioRelease, date: '2026-10-06' }] },
    ])
  })
})

describe('a month put out through its plugin (v0.226)', () => {
  const DEMO = {
    executable: 'kilna-plugin-demo',
    path: 'C:/plugins/kilna-plugin-demo.exe',
    usable: true,
    reason: null,
    enabled: true,
    settings: {},
    manifest: {
      protocol_version: 1,
      name: 'demo',
      version: '0.1.0',
      description: null,
      descriptions: {},
      settings: [],
      commands: [],
      publish: { service: 'Demo', offers: ['check', 'links'] },
    },
  }

  it('offers the month through the plugin its doors name, and queues what is left to go', async () => {
    for (const kind of workspace.profile.config.work_kinds) {
      for (const door of kind.release_kinds ?? []) {
        if (door.key === 'youtube') door.publisher = DEMO.executable
      }
    }
    const clip = workspace.releases.find((one) => one.id === IDS.youtube)!
    clip.scheduled_at = '2026-09-20'
    backend.answer('list_plugins', () => [DEMO])
    backend.answer('check_publisher', () => ({ account: 'Demo Channel' }))
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')

    fireEvent.click(within(main).getByRole('button', { name: en.calendar.more }))
    expect(
      await screen.findByRole('menuitem', {
        name: en.publish.links.menu.replace('{{service}}', 'Demo'),
      }),
    ).toBeInTheDocument()
    fireEvent.click(
      screen.getByRole('menuitem', {
        name: en.publish.queue.menuMonth.replace('{{service}}', 'Demo'),
      }),
    )
    await settled(client)

    const dialog = await screen.findByRole('dialog', {
      name: en.publish.queue.title.replace('{{service}}', 'Demo'),
    })
    // Both the clip's door and the audio's go out through it, the nearest
    // first.
    const titleOf = (id: string) => workspace.works.find((work) => work.id === id)!.title
    const rows = within(dialog).getAllByRole('listitem')
    expect(rows).toHaveLength(2)
    expect(rows[0]).toHaveTextContent(titleOf(IDS.video))
    expect(rows[1]).toHaveTextContent(titleOf(IDS.audio))
    expect(
      within(dialog).getByRole('button', {
        name: en.publish.queue.go_other.replace('{{count}}', '2').replace('{{service}}', 'Demo'),
      }),
    ).toBeEnabled()
    expect(backend.argsOf('publish_release')).toEqual([])
  })
})

describe('the pane beside the calendar (v0.169)', () => {
  it('lists the open planned slots under Plans, nearest first, and opens one', async () => {
    const plan = (id: string, workId: string, day: string) => ({
      id,
      work_id: workId,
      scheduled_at: day,
      note: null,
      created_at: '2026-09-15T10:00:00Z',
      updated_at: '2026-09-15T10:00:00Z',
    })
    backend.answer('work_plans', () => [
      plan('plan-2', IDS.song, '2026-10-20'),
      plan('plan-1', IDS.draft, '2026-09-28'),
    ])
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(within(main).getByRole('radio', { name: /^Plans/ }))

    const pane = main.querySelector<HTMLElement>('[data-queue-drop]')!
    const rows = await within(pane).findAllByRole('listitem')
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringContaining('Harbour Lights'),
      expect.stringContaining('Paper Lanterns'),
    ])
    expect(within(pane).getByText(en.calendar.plansHint)).toBeVisible()

    fireEvent.click(within(rows[0]!).getByRole('button'))
    expect(await screen.findByRole('dialog', { name: 'Harbour Lights' })).toBeVisible()
  })

  it('draws what a waiting release feels like and narrows the list by it', async () => {
    const song = workspace.works.find((work) => work.id === IDS.song)!
    song.vibe = { mood: 'melancholy' }
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const pane = main.querySelector<HTMLElement>('[data-queue-drop]')!
    const before = (await within(pane).findAllByRole('listitem')).length
    // The song's audio takes the song's vibe.
    expect(within(pane).getAllByRole('img', { name: 'Melancholy' }).length).toBeGreaterThan(0)

    fireEvent.click(within(pane).getByRole('button', { name: en.calendar.queueVibeFilter }))
    fireEvent.click(await screen.findByRole('button', { name: 'Joyful' }))
    await waitFor(() => expect(within(pane).getByText(en.calendar.queueNoMatch)).toBeVisible())
    fireEvent.click(screen.getByRole('button', { name: 'Joyful' }))
    fireEvent.click(screen.getByRole('button', { name: 'Melancholy' }))
    await waitFor(() => {
      const shown = within(pane).queryAllByRole('listitem')
      expect(shown.length).toBeGreaterThan(0)
      expect(shown.length).toBeLessThanOrEqual(before)
      for (const row of shown) {
        expect(within(row).getByRole('img', { name: 'Melancholy' })).toBeInTheDocument()
      }
    })
  })
})

describe('the calendar for the session (v0.195)', () => {
  const rail = () => screen.getByRole('navigation', { name: en.nav.screens })
  const month = () => screen.getByRole('heading', { level: 1 }).textContent

  it('stands on the month it was left on when come to again from the rail', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    const now = month()
    fireEvent.click(screen.getByRole('button', { name: en.calendar.nextMonth }))
    const next = month()
    expect(next).not.toBe(now)
    fireEvent.change(screen.getByRole('textbox', { name: en.calendar.queueSearch }), {
      target: { value: 'tide' },
    })

    fireEvent.click(within(rail()).getByRole('link', { name: en.nav.catalogue }))
    await settled(client)
    fireEvent.click(within(rail()).getByRole('link', { name: en.nav.calendar }))
    await settled(client)

    expect(month()).toBe(next)
    expect(screen.getByRole('textbox', { name: en.calendar.queueSearch })).toHaveValue('tide')

    // Today is still the way to now.
    fireEvent.click(screen.getByRole('button', { name: en.calendar.today }))
    expect(month()).toBe(now)
  })

  it("opens a booked release's work with a click, on its Overview", async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(await within(main).findByText('Paper Lanterns — audio', { exact: true }))

    await screen.findByRole('heading', { level: 1, name: /^Paper Lanterns/ })
    const tabs = screen.getByRole('navigation', { name: en.card.tabs })
    expect(
      within(tabs).getByRole('link', { name: new RegExp(`^${en.card.tab.overview}`) }),
    ).toHaveAttribute('aria-current', 'page')
    // No dialog over the month on the way.
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it("opens a planned slot's work with a click, and its form from the menu", async () => {
    backend.answer('work_plans', () => [
      {
        id: 'plan-harbour',
        work_id: IDS.draft,
        scheduled_at: '2026-09-22',
        note: null,
        created_at: NOW,
        updated_at: NOW,
      },
    ])
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    const slot = () => within(main).findByText('Harbour Lights', { exact: true })

    fireEvent.contextMenu(await slot())
    const items = (await screen.findAllByRole('menuitem')).map((item) => item.textContent)
    expect(items[0]).toBe(en.workPlan.edit)
    fireEvent.click(screen.getByRole('menuitem', { name: en.workPlan.edit }))
    const form = await screen.findByRole('dialog', { name: 'Harbour Lights' })
    expect(within(form).getByText(en.workPlan.description)).toBeInTheDocument()
    fireEvent.keyDown(form, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())

    fireEvent.click(await slot())
    expect(
      await screen.findByRole('heading', { level: 1, name: /^Harbour Lights/ }),
    ).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it("offers the release's own form from the chip's menu, before the day's", async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.contextMenu(await within(main).findByText('Paper Lanterns — audio', { exact: true }))

    const items = (await screen.findAllByRole('menuitem')).map((item) => item.textContent)
    expect(items[0]).toBe(en.calendar.editRelease)
    expect(items).toContain(en.calendar.addOnDay)
  })
})
