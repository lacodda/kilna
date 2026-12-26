import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { ProfileConfig, VersionRole, WorkKind } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { openProfilePart } from '@/test/profile'

/*
 * What each door will not let a release out without (v0.97), ticked in the
 * profile's draft: a version of a role, a cover, a field written. Unticking
 * writes `false` rather than dropping the word, so the upgrade that carries
 * the shipped profile forward at the next start does not tick it back.
 */

let backend: Backend
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  // The audio kind alone: what is tested here is one kind's doors.
  const config = workspace.profile.config
  // An audio release names no roles of its own since v0.117; the checklist
  // offers a kind's roles, so this one is given the clip's concept.
  const concept: VersionRole[] = [{ key: 'plot', label: { en: 'Concept', ru: 'Концепция' } }]
  config.work_kinds = config.work_kinds
    .filter((kind) => kind.key === 'audio')
    .map((kind) => ({ ...kind, version_roles: concept }))
  config.prompts = config.prompts.slice(0, 2)
  backend = mockBackend({
    ...answersFor(workspace),
    update_profile_config: ({ config }) => {
      workspace.profile = { ...workspace.profile, config: config as ProfileConfig }
      return workspace.profile
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const bar = () =>
  document.querySelector<HTMLElement>(`[role="toolbar"][aria-label="${en.settings.unsaved}"]`)

const door = (kind: WorkKind, key: string) => kind.release_kinds!.find((d) => d.key === key)!

/** The block of one door in the checklist editor, found by its name. */
async function doorBlock(label: string) {
  return screen.findByRole('group', {
    name: en.editor.readinessOf.replace('{{door}}', label),
  })
}

describe('the checklist of a door', () => {
  it('shows what the shipped door asks for, and writes a box taken off as false', async () => {
    const { client } = renderApp('/settings/profile')
    await settled(client)
    await openProfilePart('Audio')

    const streaming = await doorBlock('Streaming')
    const cover = within(streaming).getByRole('checkbox', { name: en.readiness.cover })
    const title = within(streaming).getByRole('checkbox', { name: 'Title' })
    expect(cover).toBeChecked()
    expect(title).toBeChecked()

    fireEvent.click(cover)
    expect(bar()).not.toBeNull()
    fireEvent.click(within(bar()!).getByRole('button', { name: en.editor.save }))
    await settled(client)

    const [saved] = backend.argsOf('update_profile_config')
    const audio = (saved!.config as ProfileConfig).work_kinds.find((kind) => kind.key === 'audio')!
    expect(door(audio, 'streaming').requires_cover).toBe(false)
    expect(door(audio, 'streaming').fields!.find((field) => field.key === 'title')?.required).toBe(
      true,
    )
    expect(door(audio, 'youtube').requires_cover, 'the other door is left alone').toBe(true)
  })

  it('makes a field required, and a role a requirement of the door', async () => {
    const { client } = renderApp('/settings/profile')
    await settled(client)
    await openProfilePart('Audio')

    const youtube = await doorBlock('YouTube')
    fireEvent.click(within(youtube).getByRole('checkbox', { name: 'Tags' }))
    fireEvent.click(within(youtube).getByRole('checkbox', { name: 'Concept' }))
    fireEvent.click(within(bar()!).getByRole('button', { name: en.editor.save }))
    await settled(client)

    const [saved] = backend.argsOf('update_profile_config')
    const audio = (saved!.config as ProfileConfig).work_kinds.find((kind) => kind.key === 'audio')!
    expect(door(audio, 'youtube').fields!.find((field) => field.key === 'tags')?.required).toBe(
      true,
    )
    expect(door(audio, 'youtube').requires).toEqual(['plot'])
  })

  it('waits for a plugin where a box says so, and shows one that is gone (v1.40)', async () => {
    const audio = workspace.profile.config.work_kinds[0]!
    door(audio, 'youtube').checked_by = ['kilna-plugin-gone']
    backend.answer('list_plugins', () => [
      {
        executable: 'kilna-plugin-sound',
        path: 'C:/workspace/plugins/kilna-plugin-sound.exe',
        usable: true,
        reason: null,
        enabled: true,
        settings: {},
        manifest: {
          protocol_version: 1,
          name: 'sound',
          version: '0.1.0',
          description: null,
          descriptions: {},
          commands: [
            {
              key: 'loudness',
              label: 'Sound',
              labels: {},
              description: null,
              descriptions: {},
              target: 'check',
            },
          ],
          settings: [],
        },
      },
    ])
    const { client } = renderApp('/settings/profile')
    await settled(client)
    await openProfilePart('Audio')

    const youtube = await doorBlock('YouTube')
    const gone = within(youtube).getByRole('checkbox', { name: 'gone' })
    expect(gone).toBeChecked()
    fireEvent.click(within(youtube).getByRole('checkbox', { name: 'Sound' }))
    fireEvent.click(gone)
    fireEvent.click(within(bar()!).getByRole('button', { name: en.editor.save }))
    await settled(client)

    const [saved] = backend.argsOf('update_profile_config')
    const kept = (saved!.config as ProfileConfig).work_kinds.find((kind) => kind.key === 'audio')!
    expect(door(kept, 'youtube').checked_by).toEqual(['kilna-plugin-sound'])
  })
})
