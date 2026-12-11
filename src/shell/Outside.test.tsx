import { afterEach, describe, expect, it, vi } from 'vitest'
import { screen, waitFor } from '@testing-library/react'
import i18n from '@/i18n'
import type { ScheduledRelease, WentOut } from '@/lib/api/types'
import { wentOutNotice } from '@/lib/dueSweep'
import { tomorrowNotice } from '@/lib/weekSweep'
import { mockBackend } from '@/test/backend'
import { renderApp } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'

const t = i18n.t.bind(i18n)

afterEach(() => {
  vi.restoreAllMocks()
})

/** A release of the studio, due on `date` and lacking its cover. */
function unready(date: string): ScheduledRelease {
  const s = studio()
  const [first] = answersFor(s).calendar!({}) as ScheduledRelease[]
  return {
    ...first!,
    scheduled_at: date,
    readiness: { checks: [{ need: { kind: 'cover' }, done: false }], ready: false },
  }
}

describe('the day before a slot (v0.107)', () => {
  it('names the release, its date and what it lacks', () => {
    const release = unready('2026-09-16')
    const go = vi.fn()
    const notice = tomorrowNotice([release], studio().profile.config, t, go)

    expect(notice.title).toBe(
      `“${release.work_title}” goes out tomorrow, 2026-09-16, and is not ready.`,
    )
    expect(notice.body).toMatch(/^Missing: /)
    expect(notice.warn).toBe(true)
    notice.open?.run()
    expect(go).toHaveBeenCalledWith(`/works/${release.work_id}`)
  })

  it('counts several and opens the calendar', () => {
    const go = vi.fn()
    const notice = tomorrowNotice(
      [unready('2026-09-16'), unready('2026-09-16')],
      studio().profile.config,
      t,
      go,
    )
    expect(notice.title).toBe('2 releases go out tomorrow and are not ready')
    notice.open?.run()
    expect(go).toHaveBeenCalledWith('/calendar')
  })

  it('is said when the sweep at start finds it first, and the tray learns its words', async () => {
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    const s = studio()
    const release = unready('2026-09-16')
    const backend = mockBackend({
      ...answersFor(s),
      warn_unready_releases: () => ({ standing: 1, tomorrow: [release] }),
    })
    renderApp('/dashboard')

    expect(
      await screen.findByText(
        `“${release.work_title}” goes out tomorrow, 2026-09-16, and is not ready.`,
      ),
    ).toBeInTheDocument()
    await waitFor(() =>
      expect(backend.argsOf('set_tray_words')).toContainEqual({
        said: { open: 'Open kilna', quit: 'Quit kilna' },
      }),
    )
  })
})

describe('what went out by itself (v0.180)', () => {
  it('names the one that did and opens it', () => {
    const go = vi.fn()
    const notice = wentOutNotice([{ work_id: 'w-1', title: 'Paper Lanterns' }], t, go)
    expect(notice.title).toBe('“Paper Lanterns” went out')
    notice.open?.run()
    expect(go).toHaveBeenCalledWith('/works/w-1')
  })

  it('is looked for at start, said, and shown afresh', async () => {
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    const asked: ((out: WentOut[]) => void)[] = []
    const backend = mockBackend({
      ...answersFor(studio()),
      mark_due_releases: () => new Promise((resolve) => asked.push(resolve)),
    })
    renderApp('/calendar')
    await waitFor(() => expect(asked).toHaveLength(1))
    await waitFor(() => expect(backend.argsOf('calendar').length).toBeGreaterThan(0))
    const before = backend.argsOf('calendar').length

    asked[0]!([
      { work_id: 'w-1', title: 'Paper Lanterns' },
      { work_id: 'w-2', title: 'Harbour Lights' },
    ])
    expect(await screen.findByText('2 releases went out')).toBeInTheDocument()
    await waitFor(() => expect(backend.argsOf('calendar').length).toBeGreaterThan(before))
  })
})
