import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import type { ScheduledRelease, ScoredWork } from '@/lib/api/types'
import en from '@/i18n/locales/en.json'

/*
 * The dashboard's buttons go where their names say, and "Heard it" puts away
 * the complaint it stands beside.
 *
 * The studio is changed in two ways: the song's audio release loses its date,
 * so the scored song has nothing booked and becomes a decision to schedule;
 * and the song has not been touched since July, so a stalled-draft complaint
 * stands beside the decisions.
 */

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  workspace.releases = workspace.releases.map((release) =>
    release.id === IDS.audioRelease
      ? { ...release, scheduled_at: null, status: 'planned' }
      : release,
  )
  workspace.works = workspace.works.map((work) =>
    work.id === IDS.song ? { ...work, updated_at: '2026-07-01T10:00:00Z' } : work,
  )
  backend = mockBackend({
    ...answersFor(workspace),
    dismiss_finding: ({ key }) => ({ ...(key as object), dismissed_at: NOW }),
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** The block of the side column under the caption `title`. */
function widget(title: string): HTMLElement {
  const heading = screen.getByRole('heading', { name: title })
  return heading.closest('header')!.parentElement!
}

describe('the dashboard', () => {
  it('sends a decision to the tab its move is made on', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)

    fireEvent.click(await screen.findByRole('button', { name: en.dashboard.move.schedule }))
    await settled(client)

    // A song has no Releases tab since v0.86: it is booked through what is
    // made from it, so the move lands on its overview, where they are listed.
    expect(
      await screen.findByRole('link', { name: new RegExp(en.card.tab.overview), current: 'page' }),
    ).toBeTruthy()
  })

  // Walk of 15.12 (v0.204): a press on a card's name left /dashboard.
  it("goes where a decision's button goes from its name too", async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    const move = await screen.findByRole('button', { name: en.dashboard.move.schedule })
    const card = move.closest('[data-goes]') as HTMLElement
    const name = within(card).getByRole('heading', { level: 3 })
    fireEvent.click(within(name).getByRole('button'))
    await settled(client)
    expect(
      await screen.findByRole('link', { name: new RegExp(en.card.tab.overview), current: 'page' }),
    ).toBeTruthy()
  })

  it('puts a complaint away with "Heard it", from the list and from a decision', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)

    // Under its reason, folded: a draft that stalled has no day to it.
    const stalled = await screen.findByRole('region', { name: en.findings.group['stale-draft'] })
    expect(screen.queryByText('“Paper Lanterns” has not moved in a while')).toBeNull()
    fireEvent.click(within(stalled).getByRole('button', { expanded: false }))
    const line = screen.getByText('“Paper Lanterns” has not moved in a while').closest('li')!
    fireEvent.click(within(line).getByRole('button', { name: en.findings.dismiss }))
    await settled(client)

    // The decision's own is at the end of its row, named the same way.
    const row = screen.getByRole('heading', { name: 'Paper Lanterns', level: 3 }).closest('li')!
    fireEvent.click(within(row).getByRole('button', { name: en.findings.dismiss }))
    await settled(client)

    expect(backend.argsOf('dismiss_finding')).toEqual([
      { key: { kind: 'stale-draft', work_id: IDS.song, complaint: 'stale-draft:2' } },
      { key: { kind: 'ready-unscheduled', work_id: IDS.song, complaint: 'ready-unscheduled' } },
    ])
  })

  // Walk of 19.12 (v0.239): the week lay under twenty-eight decisions, four
  // screens down.
  it('draws the week over the decisions, and six of them before the rest', async () => {
    const { catalogue, calendar } = answersFor(studio())
    backend.answer('calendar', (args) => {
      const [first] = calendar!(args) as ScheduledRelease[]
      return [{ ...first!, scheduled_at: '2026-09-17', released_at: null, status: 'planned' }]
    })
    backend.answer('catalogue', (args) => {
      const rows = catalogue!(args) as ScoredWork[]
      const song = rows.find((row) => row.work_id === IDS.song)!
      return [
        ...rows,
        ...Array.from({ length: 8 }, (_, at) => ({
          ...song,
          work_id: `waiting-${at}`,
          title: `Waiting ${at}`,
          stale: true,
          scheduled: 0,
          released: 0,
        })),
      ]
    })
    const { client } = renderApp('/dashboard')
    await settled(client)

    const week = await screen.findByText(en.dashboard.week)
    const decisions = screen.getByText(en.dashboard.decisions)
    expect(week.compareDocumentPosition(decisions) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    const moves = () => screen.getAllByRole('button', { name: en.dashboard.move.rescore })
    expect(moves().length).toBeLessThanOrEqual(6)
    const before = moves().length
    fireEvent.click(screen.getByRole('button', { name: /^\d+ more$/ }))
    expect(moves().length).toBeGreaterThan(before)
    fireEvent.click(screen.getByRole('button', { name: en.dashboard.decisionsFewer }))
    expect(moves()).toHaveLength(before)
  })

  it('remembers a reason opened, and one folded, the next time it is drawn (v0.197)', async () => {
    const first = renderApp('/dashboard')
    await settled(first.client)
    const reason = () => screen.findByRole('region', { name: en.findings.group['stale-draft'] })
    fireEvent.click(within(await reason()).getByRole('button', { expanded: false }))
    first.unmount()

    const again = renderApp('/dashboard')
    await settled(again.client)
    expect(within(await reason()).getByRole('button', { expanded: true })).toBeVisible()
    expect(screen.getByText('“Paper Lanterns” has not moved in a while')).toBeVisible()
  })

  it('shows what the assistant is running and on which work, and says what waits once', async () => {
    backend.answer('task_queue', () => ({
      running: [`score:${IDS.draft}`],
      waiting: [`score:${IDS.video}`],
    }))
    const { client } = renderApp('/dashboard')
    await settled(client)

    const running = await vi.waitFor(() => widget(en.dashboard.running))
    expect(within(running).getByText(/Harbour Lights/)).toBeTruthy()
    expect(within(running).getByRole('progressbar')).toBeTruthy()
    // The count is the queue banner's, above the screen: the widget under it
    // does not say it a second time.
    const waiting = en.assistant.queueWaiting_one.replace('{{count}}', '1')
    expect(within(running).queryByText(waiting)).toBeNull()
    expect(screen.getAllByText(waiting)).toHaveLength(1)
  })

  it('says a batch as one line, how far it is, and not its tasks one by one (v0.178)', async () => {
    backend.answer('task_queue', () => ({
      running: [`score:${IDS.draft}`],
      waiting: [`score:${IDS.video}`],
    }))
    const item = (key: string, state: 'done' | 'running' | 'waiting') => ({
      key,
      work_id: null,
      title: key,
      state,
      line: null,
      share: null,
      why: null,
    })
    backend.answer('batches', () => [
      {
        id: 'b1',
        of: { kind: 'action', action: 'score' },
        started_at: NOW,
        items: [
          item(`score:${IDS.song}`, 'done'),
          item(`score:${IDS.draft}`, 'running'),
          item(`score:${IDS.video}`, 'waiting'),
        ],
      },
    ])
    const { client } = renderApp('/dashboard')
    await settled(client)

    const running = await vi.waitFor(() => widget(en.dashboard.running))
    expect(await within(running).findByText(/^1 of 3/)).toBeTruthy()
    expect(within(running).getAllByRole('progressbar')).toHaveLength(1)
    expect(within(running).queryByText(/Harbour Lights/)).toBeNull()
  })

  it('counts each plugin service against its month, beside what runs (v0.178)', async () => {
    backend.answer('plugin_quotas', () => ({
      'kilna-plugin-songs': [
        { month: '2026-09', used: 30, left: 470, limit: null, unit: 'credits' },
        { month: '2026-09', used: 12, left: null, limit: 60, unit: 'downloads' },
      ],
    }))
    const { client } = renderApp('/dashboard')
    await settled(client)

    // A line per unit it spends in (v0.231): the songs' credits do not
    // begin the downloads' month again.
    const quotas = await vi.waitFor(() => widget(en.plugins.quotaTitle))
    expect(within(quotas).getAllByText('songs')).toHaveLength(2)
    expect(within(quotas).getByText('This month: 30 credits spent, 470 left')).toBeTruthy()
    expect(within(quotas).getByText('This month: 12 / 60 downloads')).toBeTruthy()
    expect(within(quotas).getAllByRole('progressbar')).toHaveLength(1)
  })

  it('draws no counter while no plugin has said what it spends', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    await vi.waitFor(() => widget(en.dashboard.running))
    expect(screen.queryByRole('heading', { name: en.plugins.quotaTitle })).toBeNull()
  })
})

describe('a month short of the rhythm', () => {
  it('is said beside the decisions and opens the calendar on its month', async () => {
    const { client } = renderApp('/dashboard')
    // 15 September, a rhythm of every three days, and nothing booked for
    // October: eleven releases short of it, thirty-one days at one in three.
    const gap = await screen.findByRole('button', { name: /October 2026: 11 releases short/ })
    await settled(client)

    fireEvent.click(gap)

    expect(await screen.findByText('October 2026')).toBeVisible()
  })
})

describe('a line of the board with a day', () => {
  it('stands under Today and among the findings on its day, and takes another day from its menu', async () => {
    backend.answer('list_focus_notes', () => [
      {
        id: 'line-1',
        profile_id: 'p',
        body: 'Ask the label about the vinyl',
        work_id: null,
        position: 0,
        pinned_at: null,
        due_on: '2026-09-15',
        created_at: NOW,
        updated_at: NOW,
      },
    ])
    backend.answer('update_focus_note', ({ id, patch }) => ({ id, ...(patch as object) }))
    const { client } = renderApp('/dashboard')

    const today = await screen.findByRole('region', { name: en.focus.today })
    expect(within(today).getByText('Ask the label about the vinyl')).toBeVisible()
    expect(
      await screen.findByText(/“Ask the label about the vinyl” — its day was/),
      'said among the findings',
    ).toBeVisible()
    await settled(client)

    fireEvent.click(screen.getByRole('button', { name: en.focus.more }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.focus.dueTomorrow }))

    await vi.waitFor(() =>
      expect(backend.argsOf('update_focus_note')).toEqual([
        { id: 'line-1', patch: { due_on: '2026-09-16' } },
      ]),
    )
  })
})
