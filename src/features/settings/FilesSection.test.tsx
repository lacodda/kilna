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
