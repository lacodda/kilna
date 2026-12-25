import { afterEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor } from '@testing-library/react'
import i18n from '@/i18n'
import type { BackgroundNews, HeardComment, ScheduledRelease } from '@/lib/api/types'
import { heardNotice, wentOutNotice } from '@/lib/background'
import { tomorrowNotice } from '@/lib/weekSweep'
import { mockBackend } from '@/test/backend'
import { renderApp } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'

const t = i18n.t.bind(i18n)

afterEach(() => {
  vi.restoreAllMocks()
})

const here = (news: BackgroundNews['news']): BackgroundNews => ({
  space_id: 'here',
  space: '',
  here: true,
  news,
})

/** The background has this for the window, handed over once. */
const once = (...news: BackgroundNews[]) => ({ take_background_news: () => news.splice(0) })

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
      `“${release.work_title}” goes out tomorrow, Sep 16, and is not ready.`,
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

  it('is said when the background finds it, and the tray learns its words', async () => {
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    const s = studio()
    const release = unready('2026-09-16')
    const backend = mockBackend({
      ...answersFor(s),
      ...once(here({ kind: 'unready', tomorrow: [release] })),
    })
    renderApp('/dashboard')

    expect(
      await screen.findByText(
        `“${release.work_title}” goes out tomorrow, Sep 16, and is not ready.`,
      ),
    ).toBeInTheDocument()
    await waitFor(() =>
      expect(backend.argsOf('set_tray_words')).toContainEqual({
        said: {
          open: 'Open kilna',
          quit: 'Quit kilna',
          language: 'en',
          // What is not known here is left for the core to put in.
          refusal: expect.objectContaining({
            newer: expect.stringMatching(
              /^This is kilna \{version\}, .* of \{path\}\.$/s,
            ) as string,
            failed: '{cause}\n\nThe log is in {path}.',
          }) as object,
        },
      }),
    )
  })
})

describe('the comments that came in (v1.15)', () => {
  const latest: HeardComment = {
    id: 'c-1',
    author: '@ann',
    body: 'Which key is it in?',
    title: 'Paper Lanterns',
    url: 'https://example.com/c-1',
    picture: 'C:/covers/lanterns.png',
  }

  it('says the one there is in its own words, the answer a button away', () => {
    const go = vi.fn()
    const notice = heardNotice(1, latest, t, go)
    expect(notice).toMatchObject({
      title: '@ann on “Paper Lanterns”',
      body: 'Which key is it in?',
      picture: 'C:/covers/lanterns.png',
      link: 'https://example.com/c-1',
      waits: true,
    })
    notice.open?.run()
    expect(go).toHaveBeenCalledWith('/comments/c-1')
  })

  it('counts several, shows the latest and opens the list', () => {
    const go = vi.fn()
    const notice = heardNotice(4, { ...latest, author: null }, t, go)
    expect(notice.title).toBe('4 comments wait for an answer')
    expect(notice.body).toBe('Somebody: Which key is it in?')
    expect(notice.link).toBeNull()
    notice.open?.run()
    expect(go).toHaveBeenCalledWith('/comments')
  })
})

describe('what went out by itself (v0.180)', () => {
  it('names the one that did and opens it', () => {
    const go = vi.fn()
    const notice = wentOutNotice(
      [{ work_id: 'w-1', title: 'Paper Lanterns', url: null, picture: null }],
      t,
      go,
    )
    expect(notice.title).toBe('“Paper Lanterns” went out')
    notice.open?.run()
    expect(go).toHaveBeenCalledWith('/works/w-1')
  })

  it('is said, and what shows it is read afresh', async () => {
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    let hand: (news: BackgroundNews[]) => void = () => undefined
    const backend = mockBackend({
      ...answersFor(studio()),
      take_background_news: () => new Promise((resolve) => (hand = resolve)),
    })
    renderApp('/calendar')
    await waitFor(() => expect(backend.argsOf('take_background_news')).toHaveLength(1))
    await waitFor(() => expect(backend.argsOf('calendar').length).toBeGreaterThan(0))
    const before = backend.argsOf('calendar').length

    hand([
      here({
        kind: 'wentOut',
        works: [
          { work_id: 'w-1', title: 'Paper Lanterns', url: null, picture: null },
          { work_id: 'w-2', title: 'Harbour Lights', url: null, picture: null },
        ],
      }),
    ])
    expect(await screen.findByText('2 releases went out')).toBeInTheDocument()
    await waitFor(() => expect(backend.argsOf('calendar').length).toBeGreaterThan(before))
  })

  it('in another space names it, and opens it at the work', async () => {
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    const answers = answersFor(studio())
    const backend = mockBackend({
      ...answers,
      ...once({
        ...here({
          kind: 'wentOut',
          works: [{ work_id: 'w-1', title: 'Paper Lanterns', url: null, picture: null }],
        }),
        space_id: 'north',
        space: 'North coast',
        here: false,
      }),
      open_space: answers.current_space!,
    })
    renderApp('/calendar')
    expect(await screen.findByText('North coast: “Paper Lanterns” went out')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: i18n.t('assistant.taskOpen') }))
    await waitFor(() => expect(backend.argsOf('open_space')).toEqual([{ id: 'north' }]))
  })
})
