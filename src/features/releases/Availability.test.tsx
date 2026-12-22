import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type {
  AvailabilityRead,
  Plugin,
  Release,
  ReleaseAvailability,
  ReleasePatch,
} from '@/lib/api/types'
import { mockBackend, type Backend, type Handler } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Who can still see a release that went out (v0.249, ADR 0144): said on its
 * card beside the day it went out, kept as a person says it, and - where the
 * release's plugin can - made so on the platform from the same form.
 */

const URL = 'https://youtu.be/aaaaaaaaaaa'
const words = en.availability

const plugin = (offers: string[]): Plugin => ({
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
    publish: { service: 'Demo', offers },
  },
})

let backend: Backend
let workspace: Studio

/** A studio whose clip is out with its link, closed or not, through a plugin
 *  that offers `offers`. */
function mount(
  availability: ReleaseAvailability | null,
  offers: string[] = [],
  answers: Record<string, Handler> = {},
) {
  workspace = studio()
  for (const kind of workspace.profile.config.work_kinds) {
    for (const door of kind.release_kinds ?? []) {
      if (door.key === 'youtube') door.publisher = 'kilna-plugin-demo'
    }
  }
  const clip = workspace.releases.find((one) => one.id === IDS.youtube)!
  Object.assign(clip, {
    status: 'released',
    scheduled_at: '2026-09-01',
    released_at: '2026-09-01T12:00:00.000Z',
    url: URL,
    availability,
  })
  backend = mockBackend({
    ...answersFor(workspace),
    list_plugins: () => [plugin(offers)],
    update_release: ({ id, patch }) => {
      const release = workspace.releases.find((one) => one.id === id)!
      Object.assign(release, patch as ReleasePatch)
      return release satisfies Release
    },
    ...answers,
  })
}

/** The clip's card, with the dialog opened from the release's own menu. */
async function asked() {
  const { client } = renderApp(`/works/${IDS.video}`)
  await settled(client)
  const main = await screen.findByRole('main')
  fireEvent.click(await within(main).findByRole('button', { name: en.releases.actions }))
  fireEvent.click(await screen.findByRole('menuitem', { name: words.menu }))
  const dialog = await screen.findByRole('dialog', { name: words.title })
  return { client, main, dialog }
}

const radio = (dialog: HTMLElement, name: string) =>
  within(dialog)
    .getAllByRole('radio')
    .find((one) => one.closest('label')?.textContent?.startsWith(name))!

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('who can still see a release', () => {
  it('is kept as a person says it, with the day and why', async () => {
    mount(null)
    const { dialog } = await asked()

    expect(within(dialog).getByText(words.nowOpen)).toBeInTheDocument()
    // Nothing is changed yet, so there is nothing to save.
    expect(within(dialog).getByRole('button', { name: en.dialog.save })).toBeDisabled()
    fireEvent.click(radio(dialog, words.is.private))
    fireEvent.change(within(dialog).getByRole('textbox', { name: words.reason }), {
      target: { value: ' Mixed anew ' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: en.dialog.save }))

    await waitFor(() =>
      expect(backend.argsOf('update_release')).toEqual([
        {
          id: IDS.youtube,
          patch: {
            availability: {
              state: 'private',
              since: NOW.slice(0, 10),
              reason: 'Mixed anew',
            },
          },
        },
      ]),
    )
    // Said on the card beside the day it went out, and the way back to it.
    const main = screen.getByRole('main')
    expect(await within(main).findByRole('button', { name: /Mixed anew/ })).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: words.title })).toBeNull()
  })

  it('opens a closed one again as nothing kept', async () => {
    mount({ state: 'unlisted', since: '2026-09-02' })
    const { dialog } = await asked()

    expect(radio(dialog, words.is.unlisted)).toBeChecked()
    fireEvent.click(radio(dialog, words.is.open))
    expect(within(dialog).queryByRole('textbox', { name: words.reason })).toBeNull()
    fireEvent.click(within(dialog).getByRole('button', { name: en.dialog.save }))

    await waitFor(() =>
      expect(backend.argsOf('update_release')).toEqual([
        { id: IDS.youtube, patch: { availability: null } },
      ]),
    )
  })

  it('is made so on the platform when its plugin can, and is never deleted there', async () => {
    mount(null, ['availability', 'set_availability'], {
      change_availability: () =>
        ({
          releases: 1,
          read: 1,
          changed: [
            {
              release: IDS.youtube,
              title: 'Paper Lanterns (clip)',
              now: { state: 'private', since: NOW.slice(0, 10) },
            },
          ],
          left: [],
        }) satisfies AvailabilityRead,
    })
    const { dialog } = await asked()
    const close = words.do.private.replace('{{service}}', 'Demo')

    // Deleting is done there by hand: nothing offers to do it from here.
    fireEvent.click(radio(dialog, words.is.deleted))
    expect(within(dialog).queryByRole('checkbox')).toBeNull()
    expect(within(dialog).getByRole('button', { name: en.dialog.save })).toBeEnabled()

    fireEvent.click(radio(dialog, words.is.private))
    expect(within(dialog).getByRole('checkbox')).toBeChecked()
    fireEvent.click(within(dialog).getByRole('button', { name: close }))

    await waitFor(() => expect(backend.argsOf('change_availability')).toHaveLength(1))
    expect(backend.argsOf('change_availability')[0]).toMatchObject({
      executable: 'kilna-plugin-demo',
      release: IDS.youtube,
      closed: 'private',
      reason: null,
    })
    expect(backend.argsOf('update_release')).toEqual([])
    // By its name: a toast with a button is a dialog too.
    await waitFor(() => expect(screen.queryByRole('dialog', { name: words.title })).toBeNull())

    // The platform keeps no undo, so kilna offers how it stood there.
    fireEvent.click(await screen.findByRole('button', { name: en.undo.putBack }))
    await waitFor(() => expect(backend.argsOf('change_availability')).toHaveLength(2))
    expect(backend.argsOf('change_availability')[1]).toMatchObject({
      release: IDS.youtube,
      closed: null,
    })
    await waitFor(() =>
      expect(backend.argsOf('update_release')).toEqual([
        { id: IDS.youtube, patch: { availability: null } },
      ]),
    )
    expect(await screen.findByText(words.isBack.replace('{{service}}', 'Demo'))).toBeInTheDocument()
  })

  it('only notes it when the platform is left alone', async () => {
    mount(null, ['availability', 'set_availability'])
    const { dialog } = await asked()

    fireEvent.click(radio(dialog, words.is.private))
    fireEvent.click(within(dialog).getByRole('checkbox'))
    fireEvent.click(within(dialog).getByRole('button', { name: en.dialog.save }))

    await waitFor(() => expect(backend.argsOf('update_release')).toHaveLength(1))
    expect(backend.argsOf('change_availability')).toEqual([])
  })

  it('stays and says why when the plugin could not change it', async () => {
    mount(null, ['set_availability'], {
      change_availability: () =>
        ({
          releases: 1,
          read: 0,
          changed: [],
          left: [{ title: 'Paper Lanterns (clip)', why: 'it is on another channel' }],
        }) satisfies AvailabilityRead,
    })
    const { dialog } = await asked()

    fireEvent.click(radio(dialog, words.is.unlisted))
    fireEvent.click(
      within(dialog).getByRole('button', {
        name: words.do.unlisted.replace('{{service}}', 'Demo'),
      }),
    )

    expect(await within(dialog).findByText('it is on another channel')).toBeInTheDocument()
    expect(screen.getByRole('dialog')).toBeInTheDocument()
  })

  it('reads the platform, and the form follows what it says', async () => {
    mount(null, ['availability'], {
      check_availability: () => {
        const now: ReleaseAvailability = { state: 'deleted', since: NOW.slice(0, 10) }
        workspace.releases.find((one) => one.id === IDS.youtube)!.availability = now
        return {
          releases: 1,
          read: 1,
          changed: [{ release: IDS.youtube, title: 'Paper Lanterns (clip)', now }],
          left: [],
        } satisfies AvailabilityRead
      },
    })
    const { dialog } = await asked()

    fireEvent.click(
      within(dialog).getByRole('button', {
        name: words.checkOne.replace('{{service}}', 'Demo'),
      }),
    )

    expect(
      await within(dialog).findByText(words.foundThere.replace('{{service}}', 'Demo')),
    ).toBeInTheDocument()
    await waitFor(() => expect(radio(dialog, words.is.deleted)).toBeChecked())
    expect(backend.argsOf('check_availability')[0]).toMatchObject({ release: IDS.youtube })
  })
})

describe('where a release is drawn', () => {
  it('marks a closed one on the catalogue row of the song it was made from', async () => {
    mount({ state: 'private', since: '2026-09-02', reason: 'Mixed anew' })
    // A copy: the studio's profile is shared by every test.
    workspace.profile = {
      ...workspace.profile,
      config: { ...workspace.profile.config, catalogue_columns: ['title', 'total'] },
    }
    const { client } = renderApp('/catalogue')
    await settled(client)

    // On the clip and on the song, beside the status, whatever the columns.
    expect(await screen.findAllByText(/Mixed anew/)).toHaveLength(2)
    fireEvent.click(screen.getByRole('button', { name: /^Not open to everyone/ }))
    const rows = screen.getAllByRole('row').slice(1)
    expect(rows).toHaveLength(2)
    for (const row of rows) expect(row).toHaveTextContent('Paper Lanterns')
  })
})
