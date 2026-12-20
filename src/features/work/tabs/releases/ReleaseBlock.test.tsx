import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type {
  Asset,
  GeneratedFields,
  Release,
  ReleaseFieldValue,
  ReleasePatch,
} from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The release block (v0.80, moved to the overview in v0.90): a release is
 * edited where it stands.
 *
 * It is open in place - the date, the link, what it goes out as, the
 * files that go with it - and saves as it goes, one field at a time. Text the
 * work would write over what someone typed is shown before it lands, and what
 * is kept is exactly what was shown.
 */

const FIELDS: ReleaseFieldValue[] = [
  { key: 'title', label: 'Title', type: 'line', value: 'Paper Lanterns', has_template: true },
  {
    key: 'description',
    label: 'Description',
    type: 'text',
    value: 'Typed by hand.',
    has_template: true,
  },
  { key: 'tags', label: 'Tags', type: 'tags', value: '', has_template: false },
]

let backend: Backend
let workspace: ReturnType<typeof studio>

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    release_fields: () => FIELDS,
    preview_release_fields: () =>
      ({
        values: { title: 'Paper Lanterns', description: 'Written from the lyrics.' },
        refused: [],
      }) satisfies GeneratedFields,
    set_release_fields: ({ id }) => workspace.releases.find((r) => r.id === id)!,
    generate_release_fields: () => {
      throw new Error('the text kept was not the text shown')
    },
    // Kept, as the backend keeps it: the list read back after the save is
    // what the form follows.
    update_release: ({ id, patch }) => {
      const release = workspace.releases.find((r) => r.id === id)!
      Object.assign(release, patch as ReleasePatch)
      return release satisfies Release
    },
    list_release_assets: ({ releaseId }) =>
      releaseId === IDS.youtube
        ? ([
            {
              trial_id: null,
              id: 'a-thumb',
              profile_id: IDS.profile,
              work_id: null,
              release_id: IDS.youtube,
              kind: 'attachment',
              path: 'C:/studio/files/a-thumb.png',
              label: null,
              original_name: 'thumbnail.png',
              style_brick_id: null,
              note_id: null,
              canon_fact_id: null,
              size_bytes: 0,
              created_at: NOW,
            },
          ] satisfies Asset[])
        : [],
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** The clip's overview, where its one release stands open. */
async function opened() {
  const { client } = renderApp(`/works/${IDS.video}`)
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findByRole('combobox', { name: en.releases.kind })
  await settled(client)
  return { client, main }
}

describe('the release block', () => {
  it('stands open in place: its date, its link, its fields and its files', async () => {
    const { main } = await opened()

    // No dialog: the form is in the block, and the place is its own door.
    expect(within(main).getByRole('combobox', { name: en.releases.kind })).toHaveTextContent(
      'YouTube',
    )
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(within(main).getByRole('button', { name: en.calendar.slotDate })).toBeInTheDocument()
    expect(within(main).getByRole('textbox', { name: en.calendar.urlPrompt })).toHaveValue('')
    expect(within(main).getByRole('textbox', { name: 'Description' })).toHaveValue('Typed by hand.')
    expect(within(main).getByText('thumbnail.png')).toBeInTheDocument()
    expect(backend.argsOf('list_release_assets')).toEqual([{ releaseId: IDS.youtube }])
  })

  it('saves a link when it is left, and nothing else with it', async () => {
    const { client, main } = await opened()

    const link = within(main).getByRole('textbox', { name: en.calendar.urlPrompt })
    fireEvent.change(link, { target: { value: '  https://example.com/watch  ' } })
    await act(async () => {
      fireEvent.blur(link)
    })
    await settled(client)

    expect(backend.argsOf('update_release')).toEqual([
      { id: IDS.youtube, patch: { url: 'https://example.com/watch' } },
    ])

    // Left again untouched, it writes nothing a second time.
    await act(async () => {
      fireEvent.blur(link)
    })
    await settled(client)
    expect(backend.argsOf('update_release')).toHaveLength(1)
  })

  // Once it is out the day is a fact: the slot moved here until v0.250, and
  // the day kilna counted from stayed where the mark had put it.
  it('sets right the day it went out, in place of the slot', async () => {
    Object.assign(
      workspace.releases.find((one) => one.id === IDS.youtube)!,
      {
        status: 'released',
        scheduled_at: '2026-09-10',
        released_at: '2026-09-10T12:00:00Z',
      },
    )
    const { client, main } = await opened()
    expect(within(main).queryByRole('button', { name: en.calendar.slotDate })).toBeNull()

    fireEvent.click(within(main).getByRole('button', { name: en.releases.wentOutOn }))
    const month = await screen.findByRole('grid')
    const eighth = within(month)
      .getAllByRole('button')
      .find((one) => one.textContent === '8')!
    await act(async () => fireEvent.click(eighth))
    await settled(client)
    expect(backend.argsOf('update_release')).toEqual([
      { id: IDS.youtube, patch: { released_at: '2026-09-08' } },
    ])
  })

  it('offers only the kinds its own work goes out as', async () => {
    const { main } = await opened()

    fireEvent.click(within(main).getByRole('combobox', { name: en.releases.kind }))
    const offered = (await screen.findAllByRole('option')).map((option) => option.textContent)
    // A video's two doors - not the song's audio release.
    expect(offered).toEqual(['YouTube', 'Premiere'])
  })

  it('shows what the work would write before it replaces what was typed', async () => {
    const { client, main } = await opened()

    await act(async () => {
      fireEvent.click(within(main).getByRole('button', { name: en.releases.meta.regenerate }))
    })
    await settled(client)

    // Shown, not written: only the field that would change, under its box,
    // and the box still holds what was typed.
    expect(backend.argsOf('preview_release_fields')).toEqual([{ id: IDS.youtube }])
    expect(backend.argsOf('set_release_fields')).toEqual([])
    expect(within(main).getByText('Written from the lyrics.')).toBeInTheDocument()
    expect(within(main).getAllByText(en.releases.meta.proposed)).toHaveLength(1)
    expect(within(main).getByRole('textbox', { name: 'Description' })).toHaveValue('Typed by hand.')

    await act(async () => {
      fireEvent.click(within(main).getByRole('button', { name: en.releases.meta.replace }))
    })
    await settled(client)

    // What is kept is the text that was shown, not a second rendering.
    expect(backend.argsOf('set_release_fields')).toEqual([
      { id: IDS.youtube, values: { description: 'Written from the lyrics.' } },
    ])
    expect(within(main).queryByText(en.releases.meta.proposed)).toBeNull()
  })

  it('keeps what was typed when the preview is turned down', async () => {
    const { client, main } = await opened()

    await act(async () => {
      fireEvent.click(within(main).getByRole('button', { name: en.releases.meta.regenerate }))
    })
    await settled(client)
    fireEvent.click(within(main).getByRole('button', { name: en.releases.meta.keepMine }))

    expect(within(main).queryByText('Written from the lyrics.')).toBeNull()
    expect(backend.argsOf('set_release_fields')).toEqual([])
  })

  it('saves a time when the field is left, with the zone it is said in', async () => {
    const { client, main } = await opened()

    const time = within(main).getByLabelText(en.calendar.slotTime)
    fireEvent.change(time, { target: { value: '18:30' } })
    await act(async () => {
      fireEvent.blur(time)
    })
    await settled(client)

    const [sent] = backend.argsOf('update_release') as { id: string; patch: ReleasePatch }[]
    expect(sent?.id).toBe(IDS.youtube)
    expect(sent?.patch.scheduled_time).toBe('18:30')
    // The release had no zone: the first time typed says which one it is in.
    expect(typeof sent?.patch.time_zone).toBe('string')
    expect(sent?.patch.time_zone).not.toBe('')
  })

  it('says a picked zone, on this clock, and closes the list it was picked from', async () => {
    const workspace = studio()
    const release = workspace.releases.find((r) => r.id === IDS.youtube)!
    release.scheduled_time = '11:00'
    release.time_zone = 'America/Asuncion'
    backend = mockBackend({
      ...answersFor(workspace),
      release_fields: () => FIELDS,
      update_release: ({ id, patch }) => {
        const found = workspace.releases.find((r) => r.id === id)!
        Object.assign(found, patch as ReleasePatch)
        return found satisfies Release
      },
    })
    const { client } = renderApp(`/works/${IDS.video}`)
    await settled(client)
    const main = await screen.findByRole('main')
    const zone = await within(main).findByRole('combobox', { name: en.calendar.zone })
    expect(zone).toHaveValue('America/Asuncion')

    // Opened from the keyboard and narrowed by typing: jsdom opens Base UI's
    // list on neither a click nor a change event.
    zone.focus()
    fireEvent.keyDown(zone, { key: 'ArrowDown' })
    fireEvent.input(zone, { target: { value: 'Mosc' } })
    const moscow = await screen.findByRole('option', { name: 'Europe/Moscow' })
    await act(async () => {
      fireEvent.click(moscow)
    })
    await settled(client)

    expect(backend.argsOf('update_release')).toEqual([
      { id: IDS.youtube, patch: { time_zone: 'Europe/Moscow' } },
    ])
    expect(screen.queryByRole('option')).toBeNull()
    expect(zone).toHaveAttribute('aria-expanded', 'false')
  })

  it('says the usual hour of its kind on its day while it names none (v0.182)', async () => {
    const workspace = studio()
    const release = workspace.releases.find((r) => r.id === IDS.youtube)!
    // A Saturday, with an hour for clips on Saturdays under one for every day.
    release.scheduled_at = '2026-12-19'
    workspace.profile.config.rhythm = {
      every_days: 3,
      monthly: [],
      hours: [{ time: '12:00' }, { kind: 'video', days: ['sat'], time: '08:00' }],
    }
    backend = mockBackend({ ...answersFor(workspace), release_fields: () => FIELDS })
    const { client } = renderApp(`/works/${IDS.video}`)
    await settled(client)
    const main = await screen.findByRole('main')
    await within(main).findByRole('combobox', { name: en.releases.kind })

    expect(
      within(main).getByText(en.calendar.usualHour.replace('{{time}}', '08:00')),
    ).toBeInTheDocument()
    // Nothing is written for it: the release follows the rule.
    expect(within(main).getByLabelText(en.calendar.slotTime)).toHaveValue('')
    expect(backend.argsOf('update_release')).toEqual([])
  })

  it('keeps the place of a release that went out', async () => {
    const workspace = studio()
    const release = workspace.releases.find((r) => r.id === IDS.youtube)!
    release.status = 'released'
    release.released_at = release.scheduled_at ?? '2026-03-01'
    backend = mockBackend({ ...answersFor(workspace), release_fields: () => FIELDS })

    const { client } = renderApp(`/works/${IDS.video}`)
    await settled(client)
    const main = await screen.findByRole('main')
    const place = await within(main).findByRole('combobox', { name: en.releases.kind })
    expect(place).toBeDisabled()
  })
})

// v0.166, FR-19 19.5: a long description keeps to a few lines until it is
// asked for whole; a short one is left alone.
describe('a long text of a release', () => {
  it('offers to unfold only when there is something folded', async () => {
    const { main } = await opened()
    const box = within(main).getByRole('textbox', { name: 'Description' })
    expect(within(main).queryByRole('button', { name: en.releases.meta.unfold })).toBeNull()

    fireEvent.change(box, {
      target: { value: Array.from({ length: 12 }, () => 'A line.').join('\n') },
    })
    const unfold = await within(main).findByRole('button', { name: en.releases.meta.unfold })
    expect(unfold).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(unfold)
    expect(within(main).getByRole('button', { name: en.releases.meta.fold })).toHaveAttribute(
      'aria-expanded',
      'true',
    )
  })
})
