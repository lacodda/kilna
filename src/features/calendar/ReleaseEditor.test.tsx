import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Release, ReleasePatch, RepeatFinding } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The calendar's release dialog (v0.80): the Releases tab's form, written
 * with a Save.
 *
 * Everything the form holds waits for Save, the pin included - until v0.80
 * the pin was written the moment it was ticked while the date beside it
 * waited, and Cancel took back one and not the other. The kinds offered are
 * the work's own, and an action pressed with an edit in the form keeps the
 * edit rather than throwing it away.
 */

let backend: Backend
/** The workspace's releases, for a test that needs one in another state. */
let releases: Release[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  releases = workspace.releases
  // Wider than `Partial<Release>`: a patch's `Option<Option<T>>` fields
  // accept an explicit `null` to clear them, which a plain `Partial` does not.
  const kept = (id: unknown, patch: { [K in keyof Release]?: Release[K] | null }) => {
    const release = workspace.releases.find((r) => r.id === id)!
    Object.assign(release, patch)
    return release satisfies Release
  }
  backend = mockBackend({
    ...answersFor(workspace),
    update_release: ({ id, patch }) => kept(id, patch as ReleasePatch),
    set_slot_pin: ({ id, pinned }) => kept(id, { slot_pinned_at: pinned === true ? NOW : null }),
    unschedule_release: ({ id }) => kept(id, { scheduled_at: null, slot_pinned_at: null }),
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/**
 * The calendar, with the booked song's release open in its dialog: from the
 * chip's menu, since a click on the chip opens the work (v0.195).
 */
async function editing() {
  const { client } = renderApp('/calendar')
  await settled(client)
  const main = await screen.findByRole('main')
  fireEvent.contextMenu(await within(main).findByText('Paper Lanterns — audio', { exact: true }))
  fireEvent.click(await screen.findByRole('menuitem', { name: en.calendar.editRelease }))
  const dialog = await screen.findByRole('dialog', { name: 'Paper Lanterns — audio' })
  return { client, dialog }
}

describe("the calendar's release dialog", () => {
  it('leads to the work from a slot that went out, link or no link (FR-11 11.1)', async () => {
    // Out, and nobody wrote down where: until v0.117 such a slot had no foot
    // at all - nothing said it went out, and nothing led to its card.
    const audio = releases.find((release) => release.id === IDS.audioRelease)!
    audio.status = 'released'
    audio.released_at = audio.scheduled_at
    audio.url = null

    const { dialog } = await editing()

    expect(within(dialog).getByText(en.calendar.released)).toBeInTheDocument()
    expect(within(dialog).getByRole('button', { name: en.calendar.openWork })).toBeEnabled()
    // What changes a slot is not offered once it has gone out.
    expect(within(dialog).queryByRole('button', { name: en.calendar.unschedule })).toBeNull()
    expect(within(dialog).queryByRole('button', { name: en.calendar.markReleased })).toBeNull()
  })

  it('offers only the kinds its own work goes out as', async () => {
    const { dialog } = await editing()

    fireEvent.click(within(dialog).getByRole('combobox', { name: en.releases.kind }))
    const offered = (await screen.findAllByRole('option')).map((option) => option.textContent)
    // The audio release's own doors - not the clip's premiere.
    expect(offered).toEqual(['YouTube', 'Streaming'])
  })

  it('keeps the date only when Save is pressed, with the rest of the form', async () => {
    const { client, dialog } = await editing()

    // Named by what it is, described by what it does (wish 3649): the hint
    // was a second line inside its name.
    const pin = within(dialog).getByRole('checkbox', { name: en.calendar.pinSlot })
    expect(pin).toHaveAccessibleDescription(en.calendar.pinSlotHint)
    fireEvent.click(pin)
    await settled(client)
    expect(backend.argsOf('set_slot_pin')).toEqual([])

    await act(async () => {
      fireEvent.click(within(dialog).getByRole('button', { name: en.dialog.save }))
    })
    await settled(client)

    // The pin alone moved: nothing else is written.
    expect(backend.argsOf('set_slot_pin')).toEqual([{ id: IDS.audioRelease, pinned: true }])
    expect(backend.argsOf('update_release')).toEqual([])
    // The toast that says so is a dialog too; the editor is the one named for
    // the work.
    expect(screen.queryByRole('dialog', { name: 'Paper Lanterns — audio' })).toBeNull()
  })

  it('keeps a link typed before the release is returned to the queue', async () => {
    const { client, dialog } = await editing()

    fireEvent.change(within(dialog).getByRole('textbox', { name: en.calendar.urlPrompt }), {
      target: { value: 'https://example.com/listen' },
    })
    await act(async () => {
      fireEvent.click(within(dialog).getByRole('button', { name: en.calendar.unschedule }))
    })
    await settled(client)

    expect(backend.argsOf('update_release')).toEqual([
      { id: IDS.audioRelease, patch: { url: 'https://example.com/listen' } },
    ])
    expect(backend.argsOf('unschedule_release')).toEqual([{ id: IDS.audioRelease }])
  })

  it('says what a new day would repeat before it is saved, and saves it all the same', async () => {
    // The guard of repeats (ADR 0054): on the 24th the release's song would
    // say a rare word "Tide" said on the 20th.
    backend.answer('preview_schedule', ({ slot }) => ({
      verdict: 'empty',
      holder_title: null,
      repeats:
        slot === '2026-09-24'
          ? [
              {
                word: 'пульсар',
                level: 'red',
                why: 'rare',
                neighbour_id: 'w-tide',
                neighbour_title: 'Tide',
                day: '2026-09-20',
                booked: false,
                also: 0,
                kept: false,
              } satisfies RepeatFinding,
            ]
          : [],
    }))
    const { client, dialog } = await editing()
    const warning = 'Too close: пульсар — in “Tide”, out Sep 20'
    // The day it holds says nothing here: the month wears that mark.
    expect(within(dialog).queryByText(warning)).toBeNull()

    fireEvent.click(within(dialog).getByRole('button', { name: en.calendar.slotDate }))
    fireEvent.click(await screen.findByRole('button', { name: /September 24/ }))
    expect(await within(dialog).findByText(warning)).toBeInTheDocument()

    await act(async () => {
      fireEvent.click(within(dialog).getByRole('button', { name: en.dialog.save }))
    })
    await settled(client)
    expect(backend.argsOf('update_release')).toEqual([
      { id: IDS.audioRelease, patch: { scheduled_at: '2026-09-24' } },
    ])
  })
})
