import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { Calibration, NewScore, Work } from '@/lib/api/types'
import { readScoreDraft, SCORE_AGAIN } from '@/lib/drafts'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Old works scored again (v1.39): the old marks are told only once the new ones
 * are in, a work is recorded on all its axes, and beside it stands how far the
 * marks have moved.
 */

const OLD: Calibration['works'] = [
  { work_id: 'w-1', title: 'Pier', version_id: 'v-1', scored_at: '2026-03-14T10:00:00Z' },
  { work_id: 'w-2', title: 'Salt', version_id: 'v-2', scored_at: '2026-03-20T10:00:00Z' },
]

let given: { workId: string; score: NewScore }[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  given = []
  mockBackend({
    ...answersFor(studio()),
    score_calibration: (): Calibration => ({
      works: OLD.map((work) =>
        given.some((one) => one.workId === work.work_id)
          ? { ...work, was_and_is: [82, 74.5] }
          : work,
      ),
      axes: [],
      months: [],
      hands: [{ was: null, is: 'auto', by: -14.2, works: 37 }],
    }),
    score_work: ({ workId, score }) => {
      given.push({ workId: workId as string, score: score as NewScore })
      return { id: workId } as Work
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const scales = () => screen.getAllByRole('slider')
const mark = (at: number, key: string) => fireEvent.keyDown(scales()[at]!, { key })

async function open() {
  const { client } = renderApp('/calibration')
  await settled(client)
  await screen.findByRole('heading', { name: 'Pier' })
}

describe('Old marks, again', () => {
  it('asks for a work without a word of the marks it has', async () => {
    await open()
    expect(screen.getByText('1 of 2')).toBeInTheDocument()
    expect(screen.queryByText(/^82/)).toBeNull()
    expect(screen.getByText(`${en.score.aiOpinion} after you`)).toBeInTheDocument()
  })

  it('records a work once every axis is marked, and tells the two totals', async () => {
    await open()
    const save = screen.getByRole('button', { name: en.calibration.saveNext })
    mark(0, 'End')
    expect(readScoreDraft('w-1', SCORE_AGAIN)?.axes).not.toEqual({})
    if (scales().length > 1) expect(save).toBeDisabled()
    scales().forEach((_, at) => mark(at, 'End'))
    expect(save).toBeEnabled()

    fireEvent.click(save)
    expect(await screen.findByRole('heading', { name: 'Salt' })).toBeInTheDocument()
    expect(given).toHaveLength(1)
    expect(given[0]).toMatchObject({ workId: 'w-1', score: { version_id: 'v-1' } })
    expect(readScoreDraft('w-1', SCORE_AGAIN)).toBeUndefined()

    const row = (await screen.findByText('Pier')).closest('li')!
    expect(within(row).getByText('82.0')).toBeInTheDocument()
    expect(within(row).getByText('74.5')).toBeInTheDocument()
  })

  it('goes on to the next work with its text open, and leaves nothing of the last', async () => {
    await open()
    fireEvent.click(screen.getByRole('button', { name: en.calibration.showText }))
    scales().forEach((_, at) => mark(at, 'End'))
    const count = scales().length
    fireEvent.click(screen.getByRole('button', { name: en.calibration.saveNext }))
    expect(await screen.findByRole('heading', { name: 'Salt' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Pier' })).toBeNull()
    expect(scales()).toHaveLength(count)
  })

  it('puts a work off until the others are done', async () => {
    await open()
    fireEvent.click(screen.getByRole('button', { name: en.calibration.later }))
    expect(await screen.findByRole('heading', { name: 'Salt' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: en.calibration.later }))
    expect(await screen.findByRole('heading', { name: 'Pier' })).toBeInTheDocument()
  })

  it('scores again the works named in the address, against what they stood at', async () => {
    const space = studio()
    mockBackend({
      ...answersFor(space),
      score_work: ({ workId, score }) => {
        const [standing] = space.scores
        space.scores.unshift({
          ...standing!,
          id: 'score-2',
          total: 6,
          axes: (score as NewScore).axes,
          scored_at: '2026-12-31T10:00:00Z',
        })
        return { id: workId } as Work
      },
    })
    const { client } = renderApp(`/calibration/song?works=${IDS.song}`)
    await settled(client)
    expect(await screen.findByText('1 of 1')).toBeInTheDocument()
    scales().forEach((_, at) => mark(at, 'End'))
    fireEvent.click(screen.getByRole('button', { name: en.score.save }))
    expect(await screen.findByText(en.calibration.done)).toBeInTheDocument()
    expect(screen.getByText('7.5').closest('li')).toHaveTextContent('6.0')
  })
})
