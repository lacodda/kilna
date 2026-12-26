import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { NewPairing, Pair, Place, Side } from '@/lib/api/types'
import { loadSort } from '@/lib/catalogue'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Which of two works is stronger (v1.39): two texts without their names, an
 * answer by a key or a press, what it moved said after it, and a sitting that
 * ends in the order it made.
 */

const side = (title: string): Side => ({
  work_id: `w-${title}`,
  title,
  version_id: `v-${title}`,
  role: 'lyrics',
  body: `[Verse]\nThe words of the first one of ${title.length}`,
})
const PAIRS: Pair[] = [
  { one: side('Pier'), other: side('Lighthouse') },
  { one: side('Salt'), other: side('Pier') },
]
const place = (title: string, answers: number, at: number | null): Place => ({
  work_id: `w-${title}`,
  title,
  answers,
  place: at,
  by_score: null,
  apart: false,
  moved: null,
})

let backend: Backend
let given: NewPairing[]
/** How many pairs were answered before the sitting. */
let before: number

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  given = []
  before = 6
  backend = mockBackend({
    ...answersFor(studio()),
    next_pair: () => PAIRS[given.length % PAIRS.length]!,
    answer_pair: ({ pairing }) => {
      given.push(pairing as NewPairing)
    },
    work_places: () => ({
      enough: 3,
      works: [
        place('Pier', 4 + given.length, given.length === 0 ? 2 : 1),
        place('Salt', 2 * before - 5, 3),
        place('Lighthouse', 1 + given.length, null),
      ],
    }),
    last_undoable: () => ({
      undoable: {
        operationId: 'op-1',
        action: 'undo.pairing.answer',
        params: {},
        also: 0,
        whole: false,
        at: NOW,
      },
      blocked: null,
    }),
    undo_last: () => {
      given.pop()
      return {
        operationId: 'op-1',
        action: 'undo.pairing.answer',
        params: {},
        also: 0,
        whole: false,
        at: NOW,
      }
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open() {
  const { client } = renderApp('/pairs/song')
  await settled(client)
  await screen.findByRole('heading', { name: 'Song A' })
  return client
}
const press = (key: string) => act(async () => fireEvent.keyDown(document.body, { key }))

describe('which of two is stronger', () => {
  it('shows two texts and neither name, and says both once answered', async () => {
    const client = await open()
    expect(screen.getByText(/^Pair 1 of 20\./)).toBeInTheDocument()
    expect(screen.queryByText(/Pier|Lighthouse/)).toBeNull()

    await press('ArrowLeft')
    await settled(client)
    expect(given).toEqual([
      { one_version_id: 'v-Pier', other_version_id: 'v-Lighthouse', stronger: 'one' },
    ])
    expect(await screen.findByText(/^Pair 2 of 20\./)).toBeInTheDocument()
    expect(
      screen.getByText(
        '“Pier” is stronger than “Lighthouse” · “Pier” 2 → 1 · “Lighthouse”: 1 more answer to a place',
      ),
    ).toBeInTheDocument()
    // Twenty offers of an undo would be in the way of the next pair.
    expect(screen.queryByRole('button', { name: en.toast.undo })).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: /^B is stronger/ }))
    await waitFor(() => expect(given).toHaveLength(2))
    expect(given[1]?.stronger).toBe('other')
    await settled(client)
    await press('ArrowDown')
    await waitFor(() => expect(given[2]?.stronger).toBe('neither'))
  })

  it('takes the last answer back and shows its pair again', async () => {
    const client = await open()
    expect(screen.getByRole('button', { name: new RegExp(en.pairs.back) })).toBeDisabled()
    await press('ArrowRight')
    await settled(client)
    await screen.findByText(/^Pair 2 of 20\./)
    await press('Backspace')
    await settled(client)
    expect(given).toEqual([])
    expect(await screen.findByText(/^Pair 1 of 20\./)).toBeInTheDocument()
    expect(screen.queryByText(/Lighthouse/)).toBeNull()
  })

  it('ends in the order, which opens as the works by their place', async () => {
    await open()
    fireEvent.click(screen.getByRole('button', { name: en.pairs.finish }))
    expect(await screen.findByText('2 works have a place.', { exact: false })).toBeInTheDocument()
    expect(
      within(screen.getByRole('list', { name: en.pairs.strongest })).getAllByRole('listitem'),
    ).toHaveLength(2)

    fireEvent.click(screen.getByRole('button', { name: en.pairs.order }))
    expect(
      await screen.findByRole('columnheader', { name: new RegExp(en.catalogue.column.place) }),
    ).toBeInTheDocument()
    expect(loadSort()).toEqual({ column: 'place', direction: 'asc' })
  })

  it('says so where there are no two texts to hold side by side', async () => {
    backend.answer('next_pair', () => null)
    renderApp('/pairs')
    expect(await screen.findByText(en.pairs.none)).toBeInTheDocument()
  })
})

describe('the place in the list of works', () => {
  it('stands beside the score, and says where the two disagree', async () => {
    localStorage.setItem(
      'kilna.catalogue.sort',
      JSON.stringify({ column: 'place', direction: 'asc' }),
    )
    backend.answer('work_places', () => ({
      enough: 3,
      works: [{ ...place('x', 9, 3), work_id: IDS.song, by_score: 19, apart: true, moved: -2 }],
    }))
    const { client } = renderApp('/catalogue')
    await settled(client)
    const row = (await screen.findAllByText('Paper Lanterns'))
      .map((one) => one.closest('tr'))
      .find((one) => one !== null)!
    expect(within(row).getByText('19 by score')).toBeInTheDocument()
    expect(within(row).getByText('-2')).toBeInTheDocument()
    // The first by place, whatever its score.
    expect(row.previousElementSibling).toBeNull()

    // Another order needs no place, and the columns go as they came.
    fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${en.catalogue.total}`) }))
    await settled(client)
    expect(screen.queryByText('19 by score')).toBeNull()
  })
})
