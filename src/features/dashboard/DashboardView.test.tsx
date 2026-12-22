import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import type { ProfileConfig, ScheduledRelease, ScoredWork } from '@/lib/api/types'
import en from '@/i18n/locales/en.json'

/*
 * The dashboard shows the work in hand kind by kind, and "Heard it" puts away
 * the complaint it stands beside.
 *
 * The studio is changed in two ways: the song's audio release loses its date,
 * so the scored song has nothing booked; and the song has not been touched
 * since July, so a stalled-draft complaint stands beside.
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
  it('shows the work in hand, and opens it from anywhere on its tile (v1.18)', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)

    const songs = await screen.findByRole('region', { name: 'In hand · Song' })
    const tile = within(songs).getByRole('button', { name: 'Paper Lanterns' }).closest('li')!
    expect(within(tile).getByRole('progressbar', { name: /^50%/ })).toBeVisible()
    expect(within(tile).getByText(en.dashboard.noDay)).toBeVisible()

    fireEvent.click(within(tile).getByRole('button', { name: en.work.star }))
    await vi.waitFor(() =>
      expect(backend.argsOf('update_work')).toEqual([
        { id: IDS.song, patch: { bookmarked: true } },
      ]),
    )
    expect(screen.getByRole('region', { name: 'In hand · Song' })).toBeVisible()

    fireEvent.click(within(tile).getByRole('button', { name: 'Paper Lanterns' }))
    expect(
      await screen.findByRole('link', { name: new RegExp(en.card.tab.overview), current: 'page' }),
    ).toBeTruthy()
  })

  it('puts a complaint away with "Heard it"', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)

    // Under its reason, folded: a draft that stalled has no day to it.
    const stalled = await screen.findByRole('region', { name: en.findings.group['stale-draft'] })
    expect(screen.queryByText('“Paper Lanterns” has not moved in a while')).toBeNull()
    fireEvent.click(within(stalled).getByRole('button', { expanded: false }))
    const line = screen.getByText('“Paper Lanterns” has not moved in a while').closest('li')!
    fireEvent.click(within(line).getByRole('button', { name: en.findings.dismiss }))
    await settled(client)

    expect(backend.argsOf('dismiss_finding')).toEqual([
      { key: { kind: 'stale-draft', work_id: IDS.song, complaint: 'stale-draft:2' } },
    ])
  })

  it('draws the week over the work in hand, and six of a kind before the rest', async () => {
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
          work_id: `making-${at}`,
          title: `Making ${at}`,
          scheduled: 0,
          released: 0,
        })),
      ]
    })
    const { client } = renderApp('/dashboard')
    await settled(client)

    const week = await screen.findByRole('region', { name: en.dashboard.week })
    const songs = screen.getByRole('region', { name: 'In hand · Song' })
    expect(week.compareDocumentPosition(songs) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    const tiles = () => within(songs).getAllByRole('listitem')
    expect(tiles()).toHaveLength(6)
    fireEvent.click(within(songs).getByRole('button', { name: /^\d+ more$/ }))
    expect(tiles().length).toBeGreaterThan(8)
    fireEvent.click(within(songs).getByRole('button', { name: en.dashboard.fewer }))
    expect(tiles()).toHaveLength(6)
  })

  it('lays the panels out: moved, halved, taken off, added and put back (v1.19)', async () => {
    // The profile as it was last written: each change is made over the one
    // before, and read back between them.
    const read = answersFor(studio()).get_workspace!
    let profile = studio().profile
    backend.answer('update_profile_config', ({ config }) => {
      profile = { ...profile, config: config as ProfileConfig }
      return profile
    })
    backend.answer('get_workspace', (args) => ({ ...(read(args) as object), profile }))
    const { client } = renderApp('/dashboard')
    await settled(client)
    const laid = () =>
      (backend.argsOf('update_profile_config').at(-1) as { config: ProfileConfig }).config.dashboard

    // Nothing moves until the dashboard is being set up.
    expect(screen.queryByRole('button', { name: /^Move up/ })).toBeNull()
    fireEvent.click(await screen.findByRole('button', { name: en.dashboard.setUp }))

    fireEvent.click(screen.getByRole('button', { name: 'Move down: Next 7 days' }))
    await vi.waitFor(() =>
      expect(laid()?.lead?.slice(0, 2)).toEqual([{ id: 'kind:song' }, { id: 'week' }]),
    )
    expect(laid()?.side).toBeUndefined()

    fireEvent.click(screen.getByRole('button', { name: 'Half the width: Song' }))
    await vi.waitFor(() => expect(laid()?.lead?.[0]).toEqual({ id: 'kind:song', size: 'm' }))

    fireEvent.click(screen.getByRole('button', { name: 'Take off: Next 7 days' }))
    await vi.waitFor(() => expect(laid()?.lead?.map(({ id }) => id)).not.toContain('week'))
    fireEvent.click(screen.getByRole('button', { name: en.dashboard.week }))
    await vi.waitFor(() => expect(laid()?.lead?.at(-1)).toEqual({ id: 'week' }))

    fireEvent.click(screen.getByRole('button', { name: en.dashboard.rhythm }))
    await vi.waitFor(() => expect(laid()?.side?.at(-1)).toEqual({ id: 'rhythm' }))
    expect(widget(en.dashboard.rhythm)).toBeVisible()

    fireEvent.click(screen.getByRole('button', { name: en.dashboard.asShipped }))
    await vi.waitFor(() => expect(laid()).toBeUndefined())
    fireEvent.click(screen.getByRole('button', { name: en.dashboard.setUpDone }))
    expect(screen.queryByRole('button', { name: /^Move up/ })).toBeNull()
  })

  it.each(['table', 'chips', 'cover'] as const)('draws the work in hand as %s', async (view) => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    const songs = () => screen.getByRole('region', { name: 'In hand · Song' })
    await screen.findByRole('region', { name: 'In hand · Song' })
    fireEvent.click(within(songs()).getByRole('radio', { name: en.dashboard.view[view] }))
    await vi.waitFor(() => expect(backend.argsOf('update_profile_config')).toHaveLength(1))
    const [{ config }] = backend.argsOf('update_profile_config') as [{ config: ProfileConfig }]
    expect(config.dashboard?.lead).toContainEqual({ id: 'kind:song', view })
    expect(within(songs()).queryByRole('table') !== null).toBe(view === 'table')
    fireEvent.click(within(songs()).getByRole('button', { name: /Paper Lanterns/ }))
    expect(
      await screen.findByRole('link', { name: new RegExp(en.card.tab.overview), current: 'page' }),
    ).toBeTruthy()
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
    fireEvent.click(await screen.findByRole('button', { name: en.dashboard.setUp }))
    fireEvent.click(screen.getByRole('button', { name: en.plugins.quotaTitle }))
    fireEvent.click(screen.getByRole('button', { name: en.dashboard.setUpDone }))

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
  it('is said beside the work and opens the calendar on its month', async () => {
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
