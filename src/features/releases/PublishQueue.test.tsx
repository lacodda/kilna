import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import type { Published, ScheduledRelease } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import type { Publisher } from '@/lib/publishers'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend, type Backend, type Handler } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { PublishQueue } from './PublishQueue'

/*
 * A period put out through its door's plugin, one release after another
 * (v0.226): the account checked once before anything goes, each release
 * recorded as it comes back, one that cannot go said in its row - and a
 * plugin that stops for its allowance stopping the queue, with the rest
 * offered by hand.
 */

const DEMO: Publisher = {
  executable: 'kilna-plugin-demo',
  service: 'Demo',
  offers: ['check', 'links'],
}

const on = (id: string, title: string, day: string) =>
  ({
    id,
    work_id: `w-${id}`,
    work_title: title,
    work_kind: 'video',
    kind: 'youtube',
    status: 'planned',
    scheduled_at: day,
    scheduled_time: '18:00',
    url: null,
    readiness: { checks: [{ need: { kind: 'cover' }, done: true }], ready: true },
  }) as unknown as ScheduledRelease

const QUEUE = [
  on('r1', 'Dawn', '2027-02-02'),
  on('r2', 'Dusk', '2027-02-03'),
  on('r3', 'Noon', '2027-02-04'),
]

const refused = (code: string, message: string) => ({
  kind: 'refused',
  code,
  message,
  params: { message },
})

function mount(answers: Record<string, Handler>, releases = QUEUE) {
  const workspace = studio()
  const backend: Backend = mockBackend({ ...answersFor(workspace), ...answers })
  const onClose = vi.fn()
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <PublishQueue publisher={DEMO} releases={releases} onClose={onClose} />
      </ProfileContext.Provider>
    </Providers>,
  )
  return { backend, onClose }
}

const said = (key: string, values: Record<string, string | number>) =>
  Object.entries(values).reduce(
    (text, [name, value]) => text.replace(`{{${name}}}`, `${value}`),
    key,
  )

const row = (title: string) => screen.getByText(title).closest('li')!

describe('a period put out through its plugin', () => {
  it('checks the account once, then puts each out in turn and says how it came out', async () => {
    const { backend } = mount({
      check_publisher: () => ({ account: 'Demo Channel' }),
      publish_release: (args) => {
        const release = String(args.release)
        if (release === 'r2') return Promise.reject(refused('plugin.reported', 'Title too long'))
        return {
          released: { url: `https://demo.example/${release}` },
          recorded: release === 'r1' ? 'out' : 'linked',
          message: release === 'r3' ? 'The cover waits for processing.' : undefined,
        } satisfies Published
      },
    })

    expect(
      await screen.findByText(said(en.publish.queue.account, { account: 'Demo Channel' })),
    ).toBeInTheDocument()
    fireEvent.click(
      screen.getByRole('button', {
        name: said(en.publish.queue.go_other, { count: 3, service: 'Demo' }),
      }),
    )

    expect(
      await screen.findByText(
        said(en.publish.queue.done, { out: 1, booked: 1, failed: 1, left: 0 }),
      ),
    ).toBeInTheDocument()
    expect(
      backend.argsOf('publish_release').map((one) => (one as { release: string }).release),
    ).toEqual(['r1', 'r2', 'r3'])
    expect(backend.argsOf('check_publisher')).toHaveLength(1)
    expect(within(row('Dawn')).getByText(en.publish.queue.state.out)).toBeInTheDocument()
    expect(within(row('Dusk')).getByText('Title too long')).toBeInTheDocument()
    expect(within(row('Noon')).getByText(en.publish.queue.state.booked)).toBeInTheDocument()
    expect(within(row('Noon')).getByText('The cover waits for processing.')).toBeInTheDocument()
  })

  it('leaves behind what lacks something its door asks for, unless it is let go without', async () => {
    const bare = {
      ...QUEUE[1]!,
      readiness: { checks: [{ need: { kind: 'cover' }, done: false }], ready: false },
    } as ScheduledRelease
    const answers = {
      check_publisher: () => ({ account: 'Demo Channel' }),
      publish_release: (args: Record<string, unknown>) => ({
        released: { url: `https://demo.example/${String(args.release)}` },
        recorded: 'linked',
      }),
    }
    const { backend } = mount(answers, [QUEUE[0]!, bare, QUEUE[2]!])
    await screen.findByText(said(en.publish.queue.account, { account: 'Demo Channel' }))
    expect(
      within(row('Dusk')).getByText(said(en.calendar.notReadyHint, { list: 'a cover' })),
    ).toBeInTheDocument()

    // The button counts what goes: the ready two, or - ticked - all three.
    const go = (count: number) =>
      screen.getByRole('button', {
        name: said(en.publish.queue.go_other, { count, service: 'Demo' }),
      })
    const without = screen.getByRole('checkbox', {
      name: said(en.publish.queue.without_one, { count: 1 }),
    })
    fireEvent.click(without)
    expect(go(3)).toBeEnabled()
    fireEvent.click(without)
    fireEvent.click(go(2))

    expect(
      await screen.findByText(
        said(en.publish.queue.done, { out: 0, booked: 2, failed: 0, left: 1 }),
      ),
    ).toBeInTheDocument()
    expect(backend.argsOf('publish_release').map((one) => one.release)).toEqual(['r1', 'r3'])
    expect(within(row('Dusk')).getByText(en.publish.queue.state.held)).toBeInTheDocument()
  })

  it('stops where the allowance runs out, and offers the rest by hand', async () => {
    const { backend } = mount({
      check_publisher: () => ({ account: 'Demo Channel' }),
      publish_release: (args) =>
        args.release === 'r1'
          ? ({ released: { url: 'https://demo.example/r1' }, recorded: 'out' } satisfies Published)
          : Promise.reject(refused('plugin.quotaSpent', 'The allowance is spent until 04:00.')),
      studio_pack: () => ({ items: [], skipped: [] }),
    })

    await screen.findByText(said(en.publish.queue.account, { account: 'Demo Channel' }))
    fireEvent.click(
      screen.getByRole('button', {
        name: said(en.publish.queue.go_other, { count: 3, service: 'Demo' }),
      }),
    )

    expect(await screen.findByText('The allowance is spent until 04:00.')).toBeInTheDocument()
    expect(backend.argsOf('publish_release')).toHaveLength(2)
    expect(within(row('Noon')).getByText(en.publish.queue.state.notSent)).toBeInTheDocument()

    fireEvent.click(
      screen.getByRole('button', { name: said(en.publish.byHand_other, { count: 2 }) }),
    )
    await waitFor(() => expect(backend.argsOf('studio_pack')).toHaveLength(1))
    expect(backend.argsOf('studio_pack')[0]).toMatchObject({ workIds: ['w-r2', 'w-r3'] })
  })

  it('offers it all by hand when the check finds the allowance spent', async () => {
    const { backend } = mount({
      check_publisher: () =>
        Promise.reject(refused('plugin.quotaSpent', 'The allowance is spent until 04:00.')),
    })

    expect(await screen.findByText('The allowance is spent until 04:00.')).toBeInTheDocument()
    expect(
      screen.getByRole('button', {
        name: said(en.publish.queue.go_other, { count: 3, service: 'Demo' }),
      }),
    ).toBeDisabled()
    expect(
      screen.getByRole('button', { name: said(en.publish.byHand_other, { count: 3 }) }),
    ).toBeInTheDocument()
    expect(backend.argsOf('publish_release')).toEqual([])
  })

  it('starts nothing for a space not signed in, and offers it all by hand', async () => {
    const { backend } = mount({
      check_publisher: () => ({ message: 'The sign-in was withdrawn: sign in again.' }),
    })

    expect(await screen.findByText('The sign-in was withdrawn: sign in again.')).toBeInTheDocument()
    expect(
      screen.getByRole('button', {
        name: said(en.publish.queue.go_other, { count: 3, service: 'Demo' }),
      }),
    ).toBeDisabled()
    expect(
      screen.getByRole('button', { name: said(en.publish.byHand_other, { count: 3 }) }),
    ).toBeInTheDocument()
    expect(backend.argsOf('publish_release')).toEqual([])
  })
})
