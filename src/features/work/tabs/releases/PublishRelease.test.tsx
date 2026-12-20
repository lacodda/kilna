import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type {
  Plugin,
  Published,
  PublishPreview,
  ScheduledRelease,
  StudioItem,
} from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A release put out through the plugin its door names (v0.224, ADR 0124):
 * the button is the door's, the platform the plugin's; what goes is shown
 * before it goes, and where it went is kept - or, when it cannot be, left on
 * the screen to keep by hand.
 */

const PUBLISHER: Plugin = {
  executable: 'kilna-plugin-demo',
  path: 'C:/plugins/kilna-plugin-demo.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: {},
  manifest: {
    protocol_version: 1,
    name: 'demo',
    version: '0.1.0',
    description: null,
    descriptions: {},
    settings: [],
    commands: [],
    publish: { service: 'Demo', offers: ['sign_in', 'check'] },
  },
}

let backend: Backend
let workspace: Studio

/** The step the clip's release is handed to its plugin as. */
function stepOf(): StudioItem {
  const release = workspace.releases.find((one) => one.id === IDS.youtube)!
  return {
    release,
    work_title: 'Paper Lanterns (clip)',
    work_kind: 'video',
    door: 'YouTube',
    links: ['youtube.com'],
    door_links: ['youtube.com'],
    date: '2027-02-02',
    time: '18:00',
    time_zone: 'America/Asuncion',
    offset: '-03:00',
    offset_now: '-03:00',
    at: '2027-02-02T21:00:00Z',
    takes: 'video',
    file: 'C:/studio/works/paper-lanterns/clip.mp4',
    cover: null,
    folder: 'C:/studio/works/paper-lanterns',
    fields: [
      { key: 'title', label: 'Title', type: 'line', value: 'Paper Lanterns', has_template: true },
    ],
    publisher: PUBLISHER.executable,
  } as unknown as StudioItem
}

/** A studio whose clips go out through the demo plugin, or by hand. */
function mount(through: string | null, plugins: Plugin[] = [PUBLISHER]) {
  workspace = studio()
  for (const kind of workspace.profile.config.work_kinds) {
    for (const door of kind.release_kinds ?? []) {
      if (door.key === 'youtube') door.publisher = through ?? undefined
    }
  }
  backend = mockBackend({
    ...answersFor(workspace),
    list_plugins: () => plugins,
    release_step: () => ({ item: stepOf() }) satisfies PublishPreview,
  })
}

async function opened() {
  const { client } = renderApp(`/works/${IDS.video}`)
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findByRole('combobox', { name: en.releases.kind })
  await settled(client)
  return { client, main }
}

const OPEN = en.publish.open.replace('{{service}}', 'Demo')
const GO = en.publish.go.replace('{{service}}', 'Demo')

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('putting a release out through its plugin', () => {
  it('offers nothing for a door put out by hand', async () => {
    mount(null)
    const { main } = await opened()

    expect(within(main).queryByRole('button', { name: OPEN })).toBeNull()
  })

  it('says so where the button would be when the plugin is not here', async () => {
    mount(PUBLISHER.executable, [])
    const { main } = await opened()

    expect(within(main).getByRole('button', { name: /Put out on/ })).toBeDisabled()
    expect(
      within(main).getByText(en.publish.notInstalled.replace('{{plugin}}', PUBLISHER.executable)),
    ).toBeInTheDocument()
  })

  it('shows what goes before it goes, and keeps where it went', async () => {
    mount(PUBLISHER.executable)
    backend.answer(
      'publish_release',
      () =>
        ({
          released: { url: 'https://youtu.be/abc123' },
          recorded: 'linked',
        }) satisfies Published,
    )
    const { client, main } = await opened()

    fireEvent.click(within(main).getByRole('button', { name: OPEN }))
    await settled(client)
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText('Paper Lanterns (clip)')).toBeInTheDocument()
    expect(within(dialog).getByText('clip.mp4')).toBeInTheDocument()
    expect(within(dialog).getByText('Paper Lanterns')).toBeInTheDocument()
    expect(backend.argsOf('publish_release')).toEqual([])

    fireEvent.click(within(dialog).getByRole('button', { name: GO }))
    await settled(client)

    const [asked] = backend.argsOf('publish_release')
    expect(asked).toMatchObject({ release: IDS.youtube, today: NOW.slice(0, 10) })
    expect(
      await screen.findByText(en.publish.booked.replace('{{service}}', 'Demo')),
    ).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('says what the release lacks, and goes without it only on a tick', async () => {
    mount(PUBLISHER.executable)
    const listed = answersFor(workspace).releases_for_work!
    backend.answer('releases_for_work', (args) =>
      (listed(args) as ScheduledRelease[]).map((release) => ({
        ...release,
        readiness: {
          checks: [
            { need: { kind: 'cover' }, done: false },
            { need: { kind: 'score' }, done: true },
          ],
          ready: false,
        },
      })),
    )
    const { client, main } = await opened()

    fireEvent.click(within(main).getByRole('button', { name: OPEN }))
    await settled(client)
    const dialog = await screen.findByRole('dialog')
    const lacks = within(dialog).getByText(en.publish.lacks).closest('div')!
    expect(within(lacks).getByText(en.readiness.cover)).toBeInTheDocument()
    expect(within(lacks).queryByText(en.readiness.score)).toBeNull()
    expect(within(dialog).getByRole('button', { name: GO })).toHaveAttribute(
      'aria-disabled',
      'true',
    )
    fireEvent.click(within(dialog).getByRole('button', { name: GO }))
    expect(backend.argsOf('publish_release')).toEqual([])

    fireEvent.click(within(dialog).getByRole('checkbox', { name: en.publish.without }))
    expect(within(dialog).getByRole('button', { name: GO })).not.toHaveAttribute('aria-disabled')
  })

  it('has no cross while a release is being sent: there is only Stop', async () => {
    mount(PUBLISHER.executable)
    let finish: (reply: Published) => void = () => {}
    backend.answer('publish_release', () => new Promise<Published>((resolve) => (finish = resolve)))
    const { client, main } = await opened()

    fireEvent.click(within(main).getByRole('button', { name: OPEN }))
    await settled(client)
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByRole('button', { name: en.dialog.close })).toBeInTheDocument()

    fireEvent.click(within(dialog).getByRole('button', { name: GO }))
    expect(await within(dialog).findByRole('button', { name: en.plugins.stop })).toBeInTheDocument()
    expect(within(dialog).queryByRole('button', { name: en.dialog.close })).toBeNull()
    expect(within(dialog).queryByRole('button', { name: en.dialog.cancel })).toBeNull()

    finish({ released: { url: 'https://youtu.be/abc123' }, recorded: 'linked' })
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('leaves a link it could not keep on the screen, to keep by hand', async () => {
    mount(PUBLISHER.executable)
    backend.answer(
      'publish_release',
      () =>
        ({
          released: { url: 'https://youtu.be/abc123' },
          refused: { key: 'refusal.publish.spaceChanged', params: {} },
        }) satisfies Published,
    )
    const { client, main } = await opened()

    fireEvent.click(within(main).getByRole('button', { name: OPEN }))
    await settled(client)
    const dialog = await screen.findByRole('dialog')
    fireEvent.click(within(dialog).getByRole('button', { name: GO }))
    await settled(client)

    expect(within(dialog).getByText('https://youtu.be/abc123')).toBeInTheDocument()
    expect(within(dialog).getByText(en.refusal.publish.spaceChanged)).toBeInTheDocument()
  })

  it('offers the walk by hand when the plugin stops for its allowance', async () => {
    mount(PUBLISHER.executable)
    backend.answer('publish_release', () =>
      Promise.reject({
        kind: 'refused',
        code: 'plugin.quotaSpent',
        message: 'spent',
        params: { message: 'The allowance is spent until 04:00.' },
      }),
    )
    backend.answer('studio_pack', () => ({ items: [stepOf()], skipped: [] }))
    const { client, main } = await opened()

    fireEvent.click(within(main).getByRole('button', { name: OPEN }))
    await settled(client)
    const dialog = await screen.findByRole('dialog')
    fireEvent.click(within(dialog).getByRole('button', { name: GO }))
    await settled(client)

    expect(within(dialog).getByText('The allowance is spent until 04:00.')).toBeInTheDocument()
    expect(within(dialog).queryByRole('button', { name: GO })).toBeNull()
    fireEvent.click(within(dialog).getByRole('button', { name: en.publish.byHand_one }))
    await settled(client)

    const work = workspace.releases.find((one) => one.id === IDS.youtube)!.work_id
    expect(backend.argsOf('studio_pack')).toEqual([{ workIds: [work], today: NOW.slice(0, 10) }])
    expect(await screen.findByRole('dialog', { name: /YouTube · 1 of 1/ })).toBeInTheDocument()
  })
})

describe('a release’s numbers read again through its plugin (v0.227)', () => {
  const NUMBERS = en.publish.numbers.open.replace('{{service}}', 'Demo')

  /** The clip out with its link, through the demo plugin offering `offers`. */
  function mountOut(offers: string[]) {
    const reading: Plugin = {
      ...PUBLISHER,
      manifest: { ...PUBLISHER.manifest!, publish: { service: 'Demo', offers } },
    }
    mount(PUBLISHER.executable, [reading])
    const clip = workspace.releases.find((one) => one.id === IDS.youtube)!
    Object.assign(clip, {
      status: 'released',
      url: 'https://youtu.be/abc123',
      released_at: '2027-01-02T18:00:00.000Z',
    })
    backend = mockBackend({
      ...answersFor(workspace),
      list_plugins: () => [reading],
      refresh_numbers: () => ({ releases: 1, kept: 1, changed: [], left: [] }),
    })
  }

  it('reads the numbers of an out release when its plugin reads them', async () => {
    mountOut(['check', 'numbers'])
    const { client, main } = await opened()

    fireEvent.click(await within(main).findByRole('button', { name: NUMBERS }))
    await settled(client)
    const dialog = await screen.findByRole('dialog')
    fireEvent.click(within(dialog).getByRole('button', { name: en.publish.numbers.go }))

    expect(
      await within(dialog).findByText(
        en.publish.numbers.kept.replace('{{n}}', '1').replace('{{of}}', '1'),
      ),
    ).toBeInTheDocument()
    expect(backend.argsOf('refresh_numbers')[0]).toMatchObject({
      executable: PUBLISHER.executable,
      release: IDS.youtube,
    })
  })

  it('offers nothing when its plugin does not read numbers', async () => {
    mountOut(['check'])
    const { main } = await opened()

    expect(within(main).queryByRole('button', { name: NUMBERS })).toBeNull()
  })
})
