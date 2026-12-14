import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { ProfileConfig } from '@/lib/api/types'
import { keepProfileDraft } from '@/lib/profileDraft'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio, type Studio } from '@/test/workspace'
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
  const plan = (held: boolean) => ({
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
    expect(call?.request).toEqual({ to_root: 'E:\\channels\\cn', templates: [] })
    expect(call?.seen).toEqual(plan(false).moves)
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
