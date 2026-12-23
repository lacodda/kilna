import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { CloudSend, FileStorage, ProfileConfig } from '@/lib/api/types'
import { keepProfileDraft } from '@/lib/profileDraft'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, filesConfig, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Settings -> Files (v0.191): how a space keeps its works' files. Edited in
 * the profile's draft and saved from the bar like the rest of the profile;
 * a space that said nothing opens on kilna's own way, and its first change
 * saves the whole of it as the space's.
 */

let backend: Backend
let workspace: Studio
let saved: ProfileConfig[]

beforeEach(() => {
  workspace = studio()
  saved = []
  keepProfileDraft(workspace.profile.id, null)
  backend = mockBackend({
    ...answersFor(workspace),
    update_profile_config: ({ config }) => {
      saved.push(config as ProfileConfig)
      workspace.profile.config = config as ProfileConfig
      return workspace.profile
    },
  })
})

const open = async () => {
  const app = renderApp('/settings/files')
  await screen.findByRole('region', { name: en.filesSettings.naming })
  await settled(app.client)
  return app
}

const bar = () =>
  document.querySelector<HTMLElement>(`[role="toolbar"][aria-label="${en.settings.unsaved}"]`)

const save = async () => {
  await waitFor(() => expect(bar()).not.toBeNull())
  fireEvent.click(within(bar()!).getByRole('button', { name: en.editor.save }))
  await waitFor(() => expect(saved).toHaveLength(1))
  return saved[0]!.files!
}

describe('how a space keeps its files', () => {
  it("opens on kilna's own way, and saves the first change as the space's", async () => {
    await open()
    expect(backend.argsOf('files_config_default')).toHaveLength(1)
    expect(bar(), 'a bar before anything was edited').toBeNull()

    const bringing = screen.getByRole('region', { name: en.filesSettings.bring })
    fireEvent.click(
      within(bringing).getByRole('radio', { name: new RegExp(en.filesSettings.bringAs.move) }),
    )

    const files = await save()
    expect(files.bring).toBe('move')
    // The rest went with it, whole: the space has a way of its own now.
    expect(files.naming.template).toBe('{title} - {role} {n}')
    expect(files.subfolders.cover).toBe('images')
  })

  it('shows what the template names a file, and what it does not know', async () => {
    await open()
    const naming = screen.getByRole('region', { name: en.filesSettings.naming })
    // A still of the work last touched, as the template names it.
    const latest = [...workspace.works].sort((a, b) => b.updated_at.localeCompare(a.updated_at))[0]!
    expect(await within(naming).findByText(`${latest.title} - still 03.jpg`)).toBeVisible()

    const template = within(naming).getByRole('textbox', { name: en.filesSettings.template })
    fireEvent.change(template, { target: { value: '{title} {mood}' } })
    expect(
      await within(naming).findByText(en.filesSettings.unknown.replace('{{names}}', '{mood}')),
    ).toBeVisible()
  })

  it('puts a variable at the end of the template', async () => {
    await open()
    const naming = screen.getByRole('region', { name: en.filesSettings.naming })
    const template = within(naming).getByRole('textbox', { name: en.filesSettings.template })
    fireEvent.change(template, { target: { value: '{title} ' } })
    fireEvent.click(within(naming).getByRole('button', { name: '{date}' }))
    expect(template).toHaveValue('{title} {date}')

    const files = await save()
    expect(files.naming.template).toBe('{title} {date}')
  })

  it('links only what it looks for across the space', async () => {
    await open()
    const twice = screen.getByRole('region', { name: en.filesSettings.duplicates })
    const link = within(twice).getByRole('radio', {
      name: new RegExp(en.filesSettings.actionIs.link),
    })
    expect(link).toHaveAttribute('aria-disabled', 'true')

    fireEvent.click(
      within(twice).getByRole('radio', { name: new RegExp(en.filesSettings.scopeIs.space) }),
    )
    await waitFor(() => expect(link).not.toHaveAttribute('aria-disabled', 'true'))
    fireEvent.click(link)

    const files = await save()
    expect(files.duplicates).toEqual({ scope: 'space', action: 'link' })
  })

  it('keeps the media folder and the reading for duplicates here, beside the rest', async () => {
    await open()
    expect(screen.getByText(en.data.mediaFolder)).toBeVisible()
    const twice = screen.getByRole('region', { name: en.filesSettings.duplicates })
    expect(within(twice).getByRole('button', { name: en.duplicates.findInSpace })).toBeVisible()
  })
})

/*
 * The media folder moved (v0.192): the works' folders go with it, each
 * where its kind's template - changed in the same step - puts it. The plan
 * is shown before anything moves, and moved exactly as shown.
 */
describe('moving the media folder', () => {
  const RESTING = {
    from: 'D:\\media\\_library',
    to: 'E:\\channels\\cn\\_library',
    works: [],
    files: 2,
    bytes: 10,
  }
  const plan = (held: boolean, rest = false) => ({
    from_root: 'D:\\media',
    to_root: 'E:\\channels\\cn',
    moves: [
      {
        from: 'D:\\media\\songs\\a1',
        to: 'E:\\channels\\cn\\tracks\\a1',
        works: ['Paper Lanterns'],
        files: 3,
        bytes: 3000,
      },
    ],
    rest: rest ? [RESTING] : [],
    held: held
      ? [{ from: 'D:\\media\\songs\\b2', to: null, works: ['Tide'], reason: 'unfilled' }]
      : [],
    templates: [{ kind: 'song', before: '{kind}s/{id}', after: 'tracks/{id}' }],
    left: { files: 2, bytes: 10, names: ['_library'], more: false },
    same_volume: false,
    files: 3,
    bytes: 3000,
  })

  it('shows what moves and where, and moves it as shown', async () => {
    backend.answer('media_root', () => 'D:\\media')
    backend.answer('media_move_plan', () => plan(false))
    backend.answer('move_media_folder', () => ({
      root: 'E:\\channels\\cn',
      folders: 1,
      files: 3,
    }))
    await open()

    fireEvent.click(screen.getByRole('button', { name: en.data.mediaFolderMove }))
    const dialog = await screen.findByRole('dialog', { name: en.mediaMove.title })
    fireEvent.change(within(dialog).getByLabelText(en.mediaMove.to), {
      target: { value: 'E:\\channels\\cn' },
    })
    const list = await within(dialog).findByRole('list', { name: en.mediaMove.list })
    expect(within(list).getByText('songs\\a1')).toBeVisible()
    expect(within(dialog).getByText(/_library/)).toBeVisible()

    fireEvent.click(within(dialog).getByRole('button', { name: en.mediaMove.confirm }))
    await waitFor(() => expect(backend.argsOf('move_media_folder')).toHaveLength(1))
    const [call] = backend.argsOf('move_media_folder')
    expect(call?.request).toEqual({ to_root: 'E:\\channels\\cn', templates: [], rest: false })
    expect(call?.seen).toEqual(plan(false).moves)
  })

  it("takes what lies in no work's folder too when asked, as shown (v0.264)", async () => {
    backend.answer('media_root', () => 'D:\\media')
    backend.answer('media_move_plan', (args) =>
      plan(false, (args.request as { rest: boolean }).rest),
    )
    backend.answer('move_media_folder', () => ({
      root: 'E:\\channels\\cn',
      folders: 2,
      files: 5,
    }))
    await open()

    fireEvent.click(screen.getByRole('button', { name: en.data.mediaFolderMove }))
    const dialog = await screen.findByRole('dialog', { name: en.mediaMove.title })
    fireEvent.change(within(dialog).getByLabelText(en.mediaMove.to), {
      target: { value: 'E:\\channels\\cn' },
    })
    fireEvent.click(await within(dialog).findByRole('checkbox', { name: en.mediaMove.rest }))
    const rest = await within(dialog).findByRole('list', { name: en.mediaMove.restList })
    // From and to: the same place under each folder.
    expect(within(rest).getAllByText('_library')).toHaveLength(2)
    expect(within(dialog).queryByText(/stays where it is \(/)).toBeNull()

    const move = within(dialog).getByRole('button', { name: en.mediaMove.confirm })
    await waitFor(() => expect(move).toBeEnabled())
    fireEvent.click(move)
    await waitFor(() => expect(backend.argsOf('move_media_folder')).toHaveLength(1))
    const [call] = backend.argsOf('move_media_folder')
    expect(call?.request).toEqual({ to_root: 'E:\\channels\\cn', templates: [], rest: true })
    expect(call?.seen).toEqual([...plan(false).moves, RESTING])
  })

  it('moves nothing while a folder is held, and says why', async () => {
    backend.answer('media_root', () => 'D:\\media')
    backend.answer('media_move_plan', () => plan(true))
    await open()

    fireEvent.click(screen.getByRole('button', { name: en.data.mediaFolderMove }))
    const dialog = await screen.findByRole('dialog', { name: en.mediaMove.title })
    fireEvent.change(within(dialog).getByLabelText(en.mediaMove.to), {
      target: { value: 'E:\\channels\\cn' },
    })
    expect(await within(dialog).findByText(new RegExp(en.mediaMove.held.unfilled))).toBeVisible()
    expect(within(dialog).getByRole('button', { name: en.mediaMove.confirm })).toBeDisabled()
  })
})

describe("the space's cloud (v0.193)", () => {
  const MEGA = {
    executable: 'kilna-plugin-mega',
    service: 'MEGA',
    usable: true,
    enabled: true,
  }

  it('says when no storage plugin is installed', async () => {
    await open()
    const cloud = screen.getByRole('region', { name: en.cloudSettings.title })
    expect(within(cloud).getByText(en.cloudSettings.noPlugin)).toBeVisible()
    for (const service of ['MEGA', 'S3', 'WebDAV', 'rclone']) {
      expect(within(cloud).getByRole('button', { name: service })).toBeVisible()
    }
    expect(within(cloud).queryByRole('button', { name: en.cloudSettings.check })).toBeNull()
    // Nothing to send to: no way to send.
    expect(within(cloud).queryByRole('button', { name: en.cloudSettings.everything })).toBeNull()
  })

  it('keeps a plugin, a folder and what a freed file becomes, with the profile', async () => {
    backend = mockBackend({
      ...answersFor(workspace),
      cloud_storages: () => [MEGA],
      update_profile_config: ({ config }) => {
        saved.push(config as ProfileConfig)
        workspace.profile.config = config as ProfileConfig
        return workspace.profile
      },
    })
    await open()
    const cloud = screen.getByRole('region', { name: en.cloudSettings.title })

    fireEvent.click(within(cloud).getByRole('combobox', { name: en.cloudSettings.plugin }))
    // Base UI takes an option on the press, as a mouse gives it.
    const mega = await screen.findByRole('option', { name: 'MEGA' })
    fireEvent.pointerDown(mega, { pointerType: 'mouse' })
    fireEvent.click(mega)
    fireEvent.change(within(cloud).getByRole('textbox', { name: en.cloudSettings.folder }), {
      target: { value: '/kilna/Dawn Chorus' },
    })
    fireEvent.click(
      within(cloud).getByRole('radio', { name: new RegExp(en.cloudSettings.freedAs.delete) }),
    )
    // What is typed is not where files go until it is saved.
    expect(within(cloud).getByText(en.cloudSettings.saveFirst)).toBeVisible()
    // The space's own copies (v0.222): one on this disk, a quarter in the
    // cloud.
    const choose = async (field: string, name: string) => {
      fireEvent.click(within(cloud).getByRole('combobox', { name: field }))
      const option = await screen.findByRole('option', { name })
      fireEvent.pointerDown(option, { pointerType: 'mouse' })
      fireEvent.click(option)
    }
    await choose(en.cloudSettings.copiesOnDisk, en.cloudSettings.copiesOnDiskCount_one)
    await choose(
      en.cloudSettings.copiesDays,
      en.cloudSettings.copiesDaysCount_other.replace('{{count}}', '90'),
    )

    const files = await save()
    expect(files.cloud).toEqual({
      plugin: 'kilna-plugin-mega',
      folder: '/kilna/Dawn Chorus',
      freed: 'delete',
      rules: [],
      automatic: false,
      sendNew: false,
      copies: { onDisk: 1, days: 90 },
    })
  })

  it('asks the chosen storage before it is saved, and says why it cannot be used', async () => {
    let answers = false
    backend = mockBackend({
      ...answersFor(workspace),
      cloud_storages: () => [MEGA],
      cloud_check: () => {
        if (answers) return false
        throw {
          kind: 'refused',
          code: 'plugin.reported',
          message: 'MEGAcmd is not logged in',
          params: { message: 'MEGAcmd is not logged in' },
        }
      },
    })
    await open()
    const cloud = screen.getByRole('region', { name: en.cloudSettings.title })
    // What is here already is not offered again.
    expect(await within(cloud).findByText(en.cloudSettings.morePlugins)).toBeVisible()
    expect(within(cloud).queryByRole('button', { name: 'MEGA' })).toBeNull()

    fireEvent.click(within(cloud).getByRole('combobox', { name: en.cloudSettings.plugin }))
    const mega = await screen.findByRole('option', { name: 'MEGA' })
    fireEvent.pointerDown(mega, { pointerType: 'mouse' })
    fireEvent.click(mega)
    fireEvent.change(within(cloud).getByRole('textbox', { name: en.cloudSettings.folder }), {
      target: { value: '/kilna/Dusk' },
    })
    const check = () => within(cloud).getByRole('button', { name: en.cloudSettings.check })
    fireEvent.click(check())
    expect(await screen.findByText(/MEGAcmd is not logged in/)).toBeVisible()

    answers = true
    await waitFor(() => expect(check()).toBeEnabled())
    fireEvent.click(check())
    expect(
      await within(cloud).findByText(en.cloudSettings.answersNew.replace('{{service}}', 'MEGA')),
    ).toBeVisible()
    expect(backend.argsOf('cloud_check').at(-1)).toEqual({
      plugin: 'kilna-plugin-mega',
      folder: '/kilna/Dusk',
      language: 'en',
    })
  })

  it('takes what the cloud holds, and shows what waits and what failed', async () => {
    workspace.profile.config = {
      ...workspace.profile.config,
      files: {
        ...filesConfig(),
        cloud: {
          plugin: 'kilna-plugin-mega',
          folder: '/kilna/Dawn Chorus',
          freed: 'recycleBin',
          rules: [],
          automatic: false,
          sendNew: false,
          copies: { onDisk: 2, days: 30 },
        },
      },
    }
    backend = mockBackend({
      ...answersFor(workspace),
      cloud_storages: () => [MEGA],
      cloud_take_stock: () => ({
        matched: 12,
        only_there: 3,
        changed: ['a/b.wav'],
        lost: [],
        tidied: 2,
      }),
      cloud_retry: () => 1,
      cloud_only_there: () => 3,
      update_profile_config: ({ config }) => {
        saved.push(config as ProfileConfig)
        workspace.profile.config = config as ProfileConfig
        return workspace.profile
      },
      cloud_transfers: () => [
        {
          id: 't-1',
          written: 'Music/2026-12/take.wav',
          direction: 'up',
          free: true,
          size: 4096,
          state: 'failed',
          error: {
            kind: 'refused',
            code: 'cloud.notThere',
            message: 'not there',
            params: { path: '/take.wav' },
          },
        },
      ],
    })
    await open()
    const cloud = screen.getByRole('region', { name: en.cloudSettings.title })

    fireEvent.click(within(cloud).getByRole('button', { name: en.cloudSettings.take }))
    expect(
      await within(cloud).findByText(
        en.cloudSettings.stock
          .replace('{{matched}}', '12')
          .replace('{{onlyThere}}', '3')
          .replace('{{changed}}', '1'),
      ),
    ).toBeVisible()
    expect(
      within(cloud).getByText(en.cloudSettings.stockTidied_other.replace('{{count}}', '2')),
    ).toBeVisible()
    expect(backend.argsOf('cloud_take_stock')).toEqual([{ language: 'en' }])

    // Another folder typed (v1.26): what only this one holds stays behind.
    const leftBehind = en.cloudSettings.leftBehind_other.replace('{{count}}', '3')
    const folder = within(cloud).getByRole('textbox', { name: en.cloudSettings.folder })
    expect(within(cloud).queryByText(leftBehind)).toBeNull()
    fireEvent.change(folder, { target: { value: '/kilna/Dusk' } })
    expect(await within(cloud).findByText(leftBehind)).toBeVisible()
    fireEvent.change(folder, { target: { value: '/kilna/Dawn Chorus' } })
    expect(within(cloud).queryByText(leftBehind)).toBeNull()

    // A failure says why, in the window's words, and is tried again.
    const queue = within(cloud).getByRole('list', { name: en.cloudSettings.queueLabel })
    expect(within(queue).getByText('take.wav')).toBeVisible()
    expect(
      within(queue).getByText(en.refusal.cloud.notThere.replace('{{path}}', '/take.wav')),
    ).toBeVisible()
    fireEvent.click(
      within(cloud).getByRole('button', {
        name: en.cloudSettings.retry_one.replace('{{count}}', '1'),
      }),
    )
    await waitFor(() => expect(backend.argsOf('cloud_retry')).toHaveLength(1))

    // New files go up by themselves once asked, saved with the space (v0.261).
    fireEvent.click(within(cloud).getByRole('checkbox', { name: en.cloudSettings.sendNew }))
    expect((await save()).cloud?.sendNew).toBe(true)
  })
})

describe('what the files take, and what leaves the disk (v0.201)', () => {
  const PLACE = {
    plugin: 'kilna-plugin-mega',
    folder: '/kilna/Dawn Chorus',
    freed: 'recycleBin' as const,
    copies: { onDisk: 2, days: 30 },
  }
  const tally = (files: number, bytes: number) => ({ files, bytes })
  const STORAGE: FileStorage = {
    root: true,
    here: tally(40, 9_000_000_000),
    up: tally(12, 2_000_000_000),
    only_there: tally(5, 1_000_000_000),
    heaviest: [
      {
        work_id: 'w-harbour',
        title: 'Harbour lights',
        kind: 'video',
        here: tally(10, 4_000_000_000),
        only_there: tally(2, 500_000_000),
      },
    ],
    offload: {
      works: [
        {
          work_id: 'w-harbour',
          title: 'Harbour lights',
          kind: 'video',
          files: [
            {
              path: 'D:\\media\\h\\raw\\take-1.wav',
              relative: 'raw/take-1.wav',
              size: 3_000_000_000,
              up: false,
            },
            {
              path: 'D:\\media\\h\\raw\\take-2.wav',
              relative: 'raw/take-2.wav',
              size: 1_000_000_000,
              up: true,
            },
          ],
        },
      ],
      total: tally(2, 4_000_000_000),
      to_send: tally(1, 3_000_000_000),
    },
    disk: { free: 50_000_000_000, total: 500_000_000_000 },
  }

  const withCloud = (
    rules: ProfileConfig['files'] extends infer F
      ? F extends { cloud: { rules: infer R } }
        ? R
        : never
      : never,
  ) => {
    workspace.profile.config = {
      ...workspace.profile.config,
      files: { ...filesConfig(), cloud: { ...PLACE, rules, automatic: false, sendNew: false } },
    }
  }

  it('adds a rule for the raw folder, says it in words, and saves it with the profile', async () => {
    await open()
    const cloud = screen.getByRole('region', { name: en.cloudSettings.title })
    const automatic = within(cloud).getByRole('checkbox', { name: en.storage.rules.automatic })
    expect(automatic, 'nothing to keep by itself without a rule').toHaveAttribute(
      'aria-disabled',
      'true',
    )

    fireEvent.click(within(cloud).getByRole('button', { name: en.storage.rules.add }))
    const rules = within(cloud).getByRole('list', { name: en.storage.rules.title })
    expect(rules).toHaveTextContent(
      en.storage.rules.said_other
        .replace('{{which}}', en.storage.rules.anyStatus)
        .replace('{{count}}', '30')
        .replace('{{where}}', 'raw'),
    )
    fireEvent.click(within(rules).getByRole('checkbox', { name: 'Released' }))
    fireEvent.click(automatic)

    const files = await save()
    expect(files.cloud?.rules).toEqual([
      { statuses: ['released'], after_days: 30, folders: ['raw'] },
    ])
    expect(files.cloud?.automatic).toBe(true)
  })

  it('says what the files take, the heaviest works, and frees what the rules name on a press', async () => {
    withCloud([{ statuses: ['released'], after_days: 30, folders: ['raw'] }])
    backend = mockBackend({
      ...answersFor(workspace),
      storage_summary: () => STORAGE,
      cloud_send: () => ({ count: 2, bytes: 4_000_000_000, skipped: [] }),
    })
    await open()
    const storage = screen.getByRole('region', { name: en.storage.title })
    const figures = await within(storage).findByLabelText(en.storage.figures)
    expect(figures).toHaveTextContent(en.storage.tally.here)
    expect(figures).toHaveTextContent('40 files')
    expect(within(storage).getByRole('link', { name: 'Harbour lights' })).toHaveAttribute(
      'href',
      '/works/w-harbour/files',
    )
    expect(within(storage).getByRole('status')).toHaveTextContent(/1 work/)

    fireEvent.click(within(storage).getByRole('button', { name: en.storage.showWhat }))
    const what = within(storage).getByRole('list', { name: en.storage.what })
    expect(within(what).getByText('raw/take-1.wav')).toBeVisible()
    expect(within(what).getByText(en.storage.upAlready)).toBeVisible()

    fireEvent.click(within(storage).getByRole('button', { name: /^Free .* now$/ }))
    await waitFor(() => expect(backend.argsOf('cloud_send')).toHaveLength(1))
    const [{ request }] = backend.argsOf('cloud_send') as [{ request: CloudSend }]
    expect(request.paths).toEqual([
      'D:\\media\\h\\raw\\take-1.wav',
      'D:\\media\\h\\raw\\take-2.wav',
    ])
    expect(request.free).toBe(true)
  })

  it('frees nothing while the space has no rule, and says where one is added', async () => {
    withCloud([])
    backend = mockBackend({ ...answersFor(workspace), storage_summary: () => STORAGE })
    await open()
    const storage = screen.getByRole('region', { name: en.storage.title })
    expect(await within(storage).findByText(en.storage.noRules)).toBeVisible()
    expect(within(storage).queryByRole('button', { name: /^Free .* now$/ })).toBeNull()
  })
})
