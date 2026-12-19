import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import type { NewNote, Note } from '@/lib/api/types'
import { blankNote } from '@/lib/notes'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A new note is a page before it is a row (v0.233). "New note" made the row
 * first, and every look at an empty editor left an "Empty note" in the list.
 */

const MADE = 'n-made'

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    create_note: ({ note }) => {
      const made: Note = {
        ...blankNote('note', []),
        ...(note as NewNote),
        id: MADE,
        created_at: NOW,
        updated_at: NOW,
      }
      workspace.notes.push(made)
      return made
    },
    update_note: ({ id, patch }) => {
      const note = workspace.notes.find((one) => one.id === id)!
      return Object.assign(note, patch)
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** Past the pause after which what was typed is written. */
const pause = () => act(() => new Promise((resolve) => setTimeout(resolve, 700)))

async function newNote() {
  const { client } = renderApp('/notes?kind=note')
  await settled(client)
  fireEvent.click(screen.getByRole('button', { name: en.notes.new }))
  const box = await screen.findByRole('textbox', { name: en.notes.bodyLabel })
  return { client, box }
}

describe('a new note', () => {
  it('leaves nothing behind when nothing was written in it', async () => {
    const { client, box } = await newNote()
    expect(box).toHaveFocus()
    // Spaces are not words.
    fireEvent.change(box, { target: { value: '  ' } })
    await pause()
    fireEvent.click(screen.getByRole('button', { name: en.notes.delete }))
    await settled(client)

    await waitFor(() =>
      expect(screen.queryByRole('textbox', { name: en.notes.bodyLabel })).toBeNull(),
    )
    expect(backend.argsOf('create_note')).toEqual([])
    expect(backend.unanswered).toEqual([])
  })

  it('is made by its first words, once, and goes on in the same box', async () => {
    const { client, box } = await newNote()
    fireEvent.change(box, { target: { value: 'The tide' } })
    await waitFor(() => expect(backend.argsOf('create_note')).toHaveLength(1))
    await settled(client)
    expect(backend.argsOf('create_note')[0]).toEqual({
      note: { body: 'The tide', kind: 'note', tags: [], state: 'fresh' },
    })

    // The caret stays where it was: the box is the one that was typed into.
    expect(screen.getByRole('textbox', { name: en.notes.bodyLabel })).toBe(box)
    fireEvent.change(box, { target: { value: 'The tide goes out' } })
    await waitFor(() =>
      expect(backend.argsOf('update_note')).toEqual([
        { id: MADE, patch: { body: 'The tide goes out' } },
      ]),
    )
    expect(backend.argsOf('create_note')).toHaveLength(1)
  })

  it('keeps the words of a note left before they were written', async () => {
    const { client, box } = await newNote()
    fireEvent.change(box, { target: { value: 'A lamp left on' } })
    // Another page at once, inside the pause: the words go in, and the new
    // page stays the one open, empty.
    fireEvent.click(screen.getByRole('button', { name: en.notes.new }))
    await waitFor(() => expect(backend.argsOf('create_note')).toHaveLength(1))
    await settled(client)
    const next = screen.getByRole('textbox', { name: en.notes.bodyLabel })
    expect(next).not.toBe(box)
    expect(next).toHaveValue('')
  })
})
