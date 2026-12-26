import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { NewMarginNote, PlacedNote } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The notes in the margin of a version (v1.38, ADR 0195), and the bar over
 * selected lines they are begun from.
 */

const LYRIC = '[Verse]\nThe old gate by the water\nIs burning still\nIs burning still'

const NOTE: PlacedNote = {
  id: 'n-1',
  profile_id: 'p-1',
  work_id: IDS.song,
  version_id: IDS.lyrics,
  role: 'lyrics',
  revision: 1,
  line: 1,
  quote: 'The old gate by the water',
  body: 'The gate comes from nowhere',
  done_at: null,
  created_at: NOW,
  updated_at: NOW,
  at: { from: 1, to: 1 },
  changed: false,
}

let backend: Backend
let kept: PlacedNote[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const place = studio()
  place.versions.find((version) => version.id === IDS.lyrics)!.body = LYRIC
  kept = [NOTE]
  backend = mockBackend(answersFor(place))
  backend.answer('list_margin_notes', () => kept)
})

afterEach(() => {
  document.getSelection()?.removeAllRanges()
  vi.useRealTimers()
})

async function openLyric() {
  const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.lyrics}`)
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findByText('[Verse]')
  // The notes are asked for once the text is there.
  await settled(client)
  return main
}

/** Selects the lines `from` to `to` of the text being read, the way a drag of
 *  the pointer leaves them. */
function select(main: HTMLElement, from: number, to: number) {
  const line = (index: number) => main.querySelector(`[data-line="${String(index)}"]`)!
  const range = document.createRange()
  range.setStart(line(from), 0)
  range.setEnd(line(to), line(to).childNodes.length)
  const selection = document.getSelection()!
  selection.removeAllRanges()
  selection.addRange(range)
  fireEvent(document, new Event('selectionchange'))
}

describe('the notes in the margin', () => {
  it('stand beside the text until they are put away, and stay away after', async () => {
    const main = await openLyric()
    const check = within(main).getByRole('button', { name: `${en.margin.title} 1` })
    expect(check).toHaveAttribute('aria-expanded', 'true')
    expect(within(main).getByText(NOTE.body)).toBeInTheDocument()

    fireEvent.click(check)
    expect(within(main).queryByText(NOTE.body)).toBeNull()
    expect(check).toHaveAttribute('aria-expanded', 'false')
    expect(JSON.parse(localStorage.getItem('kilna.versions.checks') ?? '[]')).toEqual(['notes'])
  })

  it('leave when they are dealt with', async () => {
    backend.answer('update_margin_note', () => {
      kept = [{ ...NOTE, done_at: NOW }]
      return kept[0]
    })
    const main = await openLyric()
    fireEvent.click(within(main).getByRole('button', { name: en.margin.done }))
    await waitFor(() => expect(within(main).queryByText(NOTE.body)).toBeNull())
    expect(backend.argsOf('update_margin_note')).toEqual([{ id: NOTE.id, patch: { done: true } }])
  })

  it('are kept under the text when their lines are gone', async () => {
    kept = [{ ...NOTE, at: null }]
    const main = await openLyric()
    const lost = within(main).getByRole('group', { name: en.margin.lost })
    expect(within(lost).getByText(NOTE.quote)).toBeInTheDocument()
    expect(within(lost).getByText(NOTE.body)).toBeInTheDocument()
  })

  it('are begun from the selected lines, and written with Ctrl+Enter', async () => {
    kept = []
    backend.answer('create_margin_note', ({ note }) => {
      const asked = note as NewMarginNote
      kept = [{ ...NOTE, id: 'n-2', at: asked.lines, body: asked.body }]
      return kept[0]
    })
    const main = await openLyric()
    expect(within(main).queryByRole('toolbar', { name: en.versions.picked })).toBeNull()

    select(main, 2, 3)
    const bar = await within(main).findByRole('toolbar', { name: en.versions.picked })
    fireEvent.click(within(bar).getByRole('button', { name: new RegExp(`^${en.margin.add}`) }))
    const box = await within(main).findByRole('textbox', {
      name: en.margin.about_other.replace('{{count}}', '2'),
    })
    // Nothing to save until something is said.
    expect(within(main).getByRole('button', { name: en.margin.save })).toBeDisabled()
    fireEvent.change(box, { target: { value: 'Too much fire' } })
    fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true })

    await waitFor(() =>
      expect(backend.argsOf('create_margin_note')).toEqual([
        {
          note: { version_id: IDS.lyrics, lines: { from: 2, to: 3 }, body: 'Too much fire' },
        },
      ]),
    )
    expect(await within(main).findByText('Too much fire')).toBeInTheDocument()
    expect(within(main).queryByRole('button', { name: en.margin.save })).toBeNull()
  })

  it('are begun with N, and put away with Escape', async () => {
    kept = []
    const main = await openLyric()
    select(main, 1, 1)
    await within(main).findByRole('toolbar', { name: en.versions.picked })
    fireEvent.keyDown(within(main).getByText('[Verse]'), { key: 'n', code: 'KeyN' })
    const box = await within(main).findByRole('textbox', {
      name: en.margin.about_one.replace('{{count}}', '1'),
    })
    fireEvent.keyDown(box, { key: 'Escape' })
    expect(within(main).queryByRole('button', { name: en.margin.save })).toBeNull()
    expect(backend.argsOf('create_margin_note')).toEqual([])
  })

  it('are handed over as a chat about the work, with the lines they stand at', async () => {
    backend.answer('create_chat', () => ({ id: 'chat-1', title: en.margin.chat }))
    backend.answer('start_run', () => ({ id: 'run-1' }))
    const main = await openLyric()
    fireEvent.click(within(main).getByRole('button', { name: en.margin.hand }))
    await waitFor(() => expect(backend.argsOf('start_run')).toHaveLength(1))
    const asked = JSON.stringify(backend.argsOf('start_run')[0])
    expect(asked).toContain('> The old gate by the water')
    expect(asked).toContain(NOTE.body)
  })
})

describe('the selected lines', () => {
  it('go to the register of repeats', async () => {
    const main = await openLyric()
    select(main, 1, 1)
    const bar = await within(main).findByRole('toolbar', { name: en.versions.picked })
    fireEvent.click(within(bar).getByRole('button', { name: en.register.toRegister }))
    expect(await screen.findByDisplayValue('The old gate by the water')).toBeInTheDocument()
  })
})
