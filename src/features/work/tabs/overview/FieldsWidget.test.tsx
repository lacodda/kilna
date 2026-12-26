import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { WorkPatch } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The fields widget reads the fields of the work's own kind (v0.86): the
 * audio release's variant - a choice of the shipped Studio profile, for audio
 * alone - is picked from its answers there, stored by key and read by label,
 * and is no box at all on the song it was made from.
 */

let workspace: Studio
let written: WorkPatch[]
/** How many writes the backend turns down before it takes one. */
let refusing: number

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  written = []
  refusing = 0
})

afterEach(() => {
  vi.useRealTimers()
})

/** Choose an answer the way a pointer does: the press starts on the item,
 *  which is what the picker asks of a mouse before it takes the click. */
function choose(option: HTMLElement) {
  fireEvent.pointerDown(option, { pointerType: 'mouse' })
  fireEvent.click(option)
}

/** The fields widget on the overview of `workId`, once everything answered. */
async function openFields(workId: string, kind: string) {
  mockBackend({
    ...answersFor(workspace),
    // Given the way the backend gives it: the next code, to the works named
    // that have none.
    number_works: ({ field, workIds }) => {
      for (const id of workIds as string[]) {
        const index = workspace.works.findIndex((w) => w.id === id)
        const work = workspace.works[index]!
        workspace.works[index] = { ...work, meta: { ...work.meta, [field as string]: 'CAT-001' } }
      }
      return { changed: (workIds as string[]).length, skipped: [] }
    },
    // Kept the way the backend keeps it - fields merged by key, `null`
    // emptying one - so the reads after the write see it.
    update_work: ({ id, patch }) => {
      const change = patch as WorkPatch
      if (refusing > 0) {
        refusing -= 1
        throw new Error('the disk is full')
      }
      written.push(change)
      const index = workspace.works.findIndex((w) => w.id === id)
      const work = workspace.works[index]!
      const meta = { ...work.meta }
      for (const [key, value] of Object.entries(change.meta ?? {})) {
        if (value === null) delete meta[key]
        else meta[key] = value
      }
      workspace.works[index] = { ...work, meta }
      return workspace.works[index]
    },
  })
  const view = renderApp(`/works/${workId}/overview`)
  await settled(view.client)
  const main = await screen.findByRole('main')
  const widget = await within(main).findByRole('group', {
    name: en.overview.fields.replace('{{kind}}', kind),
  })
  await settled(view.client)
  return widget
}

describe('the fields of a kind', () => {
  it('picks a choice from its answers, read by label and stored by key', async () => {
    const widget = await openFields(IDS.audio, 'Audio')

    const variant = within(widget).getByRole('combobox', { name: 'Variant' })
    expect(variant).toHaveTextContent('Original')

    fireEvent.click(variant)
    const offered = (await screen.findAllByRole('option')).map((option) => option.textContent)
    expect(offered).toEqual([
      en.fields.choiceNone,
      'Original',
      'Instrumental',
      'Slowed',
      'Sped up',
      'Remix',
    ])
    choose(screen.getByRole('option', { name: 'Sped up' }))

    await waitFor(() => expect(written).toEqual([{ meta: { variant: 'sped-up' } }]))
    // The box reads the answer by its label once it is kept.
    await waitFor(() =>
      expect(screen.getByRole('combobox', { name: 'Variant' })).toHaveTextContent('Sped up'),
    )
  })

  it('takes a choice back with the empty answer', async () => {
    const widget = await openFields(IDS.audio, 'Audio')

    fireEvent.click(within(widget).getByRole('combobox', { name: 'Variant' }))
    choose(await screen.findByRole('option', { name: en.fields.choiceNone }))

    await waitFor(() => expect(written).toEqual([{ meta: { variant: null } }]))
  })

  it('offers the next code under a numbered field nobody filled, and only there', async () => {
    // A profile that numbers its songs (ADR 0059): one song has its code,
    // the other was made before the numbering started.
    workspace.profile.config.work_meta_fields.unshift({
      key: 'code',
      label: 'Code',
      type: 'text',
      kinds: ['song'],
      numbered_from: 'CAT-001',
    })
    const song = workspace.works.find((w) => w.id === IDS.song)!
    song.meta = { ...song.meta, code: 'CAT-007' }

    const coded = await openFields(IDS.song, 'Song')
    expect(within(coded).getByRole('textbox', { name: 'Code' })).toHaveValue('CAT-007')
    expect(within(coded).queryByRole('button', { name: en.fields.giveCode })).toBeNull()
    cleanup()

    const widget = await openFields(IDS.draft, 'Song')
    fireEvent.click(within(widget).getByRole('button', { name: en.fields.giveCode }))

    await waitFor(() =>
      expect(within(widget).getByRole('textbox', { name: 'Code' })).toHaveValue('CAT-001'),
    )
    expect(within(widget).queryByRole('button', { name: en.fields.giveCode })).toBeNull()
    expect(written, 'given by the backend, not typed in').toEqual([])
  })

  it("draws no box for a field another kind's alone", async () => {
    const widget = await openFields(IDS.song, 'Song')

    // The fields every kind has are here; the audio's variant is not.
    expect(within(widget).getByRole('textbox', { name: 'BPM' })).toBeInTheDocument()
    expect(within(widget).queryByRole('combobox', { name: 'Variant' })).toBeNull()
    expect(within(widget).queryByText('Variant')).toBeNull()
  })
})

describe('fields drawn from the schema the profile describes', () => {
  it('names a date by its field, and takes it back with Clear', async () => {
    // The shared picker could not clear a date (wish 3649); a field that is
    // not required can be emptied, and is then absent.
    workspace.profile.config.work_meta_fields.unshift({
      key: 'recorded_on',
      label: 'Recorded on',
      type: 'date',
    })
    const song = workspace.works.find((w) => w.id === IDS.song)!
    song.meta = { ...song.meta, recorded_on: '2026-09-01' }
    const widget = await openFields(IDS.song, 'Song')

    const picker = within(widget).getByRole('button', { name: /^Recorded on/ })
    fireEvent.click(picker)
    fireEvent.click(await screen.findByRole('button', { name: en.fields.clearDate }))

    await waitFor(() => expect(written).toEqual([{ meta: { recorded_on: null } }]))
  })

  it('switches a yes-or-no field by its name', async () => {
    workspace.profile.config.work_meta_fields.unshift({
      key: 'explicit',
      label: 'Explicit',
      type: 'boolean',
    })
    const widget = await openFields(IDS.song, 'Song')

    fireEvent.click(within(widget).getByRole('switch', { name: 'Explicit' }))

    await waitFor(() => expect(written).toEqual([{ meta: { explicit: true } }]))
  })
})

// v0.146: the emotional arc stands with the paragraphs, at their width - in
// the grid of short fields its rows were cut off - and a box of it writes
// when it is left, not on every key.
describe('the emotional arc', () => {
  it('stands outside the grid and writes a box when it is left', async () => {
    const widget = await openFields(IDS.song, 'Song')
    expect(within(widget).queryByRole('group', { name: 'Emotional arc' })).toBeNull()
    const arc = await screen.findByRole('group', { name: 'Emotional arc' })

    fireEvent.click(within(arc).getByRole('button', { name: en.work.arcAdd }))
    await waitFor(() =>
      expect(written).toEqual([
        { meta: { emotional_arc: [{ section: '', emotion: '', intensity: 5 }] } },
      ]),
    )

    const section = await within(arc).findByRole('textbox', {
      name: en.work.arcSectionOf.replace('{{n}}', '1'),
    })
    fireEvent.focus(section)
    fireEvent.change(section, { target: { value: 'Verse' } })
    expect(written).toHaveLength(1)
    fireEvent.blur(section)
    await waitFor(() =>
      expect(written.at(-1)).toEqual({
        meta: { emotional_arc: [{ section: 'Verse', emotion: '', intensity: 5 }] },
      }),
    )
  })

  // v0.218 (8864 p.1): a failed save keeps what was typed, says so on the
  // box, and the next Enter tries the same words again - the overview's
  // boxes once put the old value back and the reader typed it all again.
  it('keeps a number whose save failed, and Enter tries it again', async () => {
    const widget = await openFields(IDS.song, 'Song')
    const bpm = within(widget).getByRole('textbox', { name: 'BPM' })
    refusing = 1

    fireEvent.focus(bpm)
    fireEvent.change(bpm, { target: { value: '104' } })
    fireEvent.keyDown(bpm, { key: 'Enter' })
    fireEvent.blur(bpm)

    await waitFor(() => expect(bpm).toHaveAttribute('data-failed'))
    expect(bpm).toHaveValue('104')
    expect(written).toEqual([])

    fireEvent.focus(bpm)
    fireEvent.keyDown(bpm, { key: 'Enter' })
    fireEvent.blur(bpm)

    await waitFor(() => expect(written).toEqual([{ meta: { bpm: 104 } }]))
    await waitFor(() => expect(bpm).not.toHaveAttribute('data-failed'))
    expect(bpm).toHaveValue('104')
  })

  describe('that names a form of the dictionary (v1.40)', () => {
    const RULES = 'Fourteen lines, and a turn before the last six.'

    beforeEach(() => {
      const { config } = workspace.profile
      config.style_types = [
        ...(config.style_types ?? []),
        { ...config.style_types![0]!, key: 'form', label: 'Forms', form: 'rules', families: [] },
      ]
      config.work_meta_fields.unshift({
        key: 'form',
        label: 'Form',
        type: 'rules',
        kinds: ['song'],
        of: 'form',
      })
      const entry = workspace.bricks[0]!
      workspace.bricks.push({
        ...entry,
        id: 'b-sonnet',
        type_key: 'form',
        name: 'Sonnet',
        label: { en: 'Sonnet', ru: 'Сонет' },
        explanation: { en: 'an argument and its answer', ru: 'довод и ответ на него' },
        description: RULES,
        status: 'ready',
        family: null,
      })
    })

    it('offers the entries and shows what the assistant is told of the one taken', async () => {
      const widget = await openFields(IDS.song, 'Song')
      expect(within(widget).queryByRole('region', { name: en.fields.rulesTold })).toBeNull()

      const box = within(widget).getByRole('combobox', { name: 'Form' })
      fireEvent.focus(box)
      const row = await screen.findByRole('option', { name: /Sonnet/ })
      expect(row).toHaveTextContent('an argument and its answer')
      choose(row)

      await waitFor(() => expect(written).toEqual([{ meta: { form: 'Sonnet' } }]))
      const told = await screen.findByRole('region', { name: en.fields.rulesTold })
      expect(told).toHaveTextContent('Form: Sonnet')
      expect(told).toHaveTextContent(RULES)
      expect(within(told).getByRole('link')).toHaveAttribute('href', '/styles/b-sonnet')
    })

    it('says of a word the dictionary does not know that it goes alone', async () => {
      const song = workspace.works.find((w) => w.id === IDS.song)!
      song.meta = { ...song.meta, form: 'letter to nobody' }

      await openFields(IDS.song, 'Song')
      const told = await screen.findByRole('region', { name: en.fields.rulesTold })
      expect(told).toHaveTextContent('Form: letter to nobody')
      expect(told).toHaveTextContent(en.fields.rulesUnknown)
      expect(within(told).getByRole('link')).toHaveAttribute('href', '/styles')
    })
  })
})
