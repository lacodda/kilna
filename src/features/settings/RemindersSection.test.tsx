import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { Need } from '@/lib/api/types'
import { needKey } from '@/lib/readiness'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What a space does not remind of (v0.268): every need of a kind's doors once,
 * ticked where it is silenced, and written the moment a box moves.
 */

let backend: Backend
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    set_quiet: ({ kind, need, quiet }) => {
      const config = structuredClone(workspace.profile.config)
      const entry = config.work_kinds.find((one) => one.key === kind)!
      const held = (entry.quiet ?? []).filter((one) => needKey(one) !== needKey(need as Need))
      entry.quiet = quiet === true ? [...held, need as Need] : held
      workspace.profile = { ...workspace.profile, config }
      return workspace.profile
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('the reminders of a space', () => {
  it('lists what a kind is asked for once, and silences and brings back one', async () => {
    const { client } = renderApp('/settings/reminders')
    await settled(client)

    const audio = await screen.findByRole('group', { name: 'Audio' })
    // Asked for by both doors, and one box all the same.
    const cover = within(audio).getByRole('checkbox', { name: en.readiness.cover })
    expect(cover).not.toBeChecked()

    fireEvent.click(cover)
    await settled(client)
    expect(backend.argsOf('set_quiet')).toEqual([
      { kind: 'audio', need: { kind: 'cover' }, quiet: true },
    ])
    expect(within(audio).getByRole('checkbox', { name: en.readiness.cover })).toBeChecked()
    // Another kind keeps its own answer.
    const video = screen.getByRole('group', { name: 'Video' })
    expect(within(video).getByRole('checkbox', { name: en.readiness.cover })).not.toBeChecked()

    fireEvent.click(within(audio).getByRole('checkbox', { name: en.readiness.cover }))
    await settled(client)
    expect(within(audio).getByRole('checkbox', { name: en.readiness.cover })).not.toBeChecked()
  })
})
