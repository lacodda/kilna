import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { ProfileConfig } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { openProfilePart } from '@/test/profile'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A kind's glyph, colour and the tabs of its card (v1.40, ADR 0210), chosen
 * in the profile's editor and drawn there as the card would be.
 */

const words = en.editor.look
let backend: Backend
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  const { config } = workspace.profile
  config.work_kinds = config.work_kinds.slice(0, 1)
  config.prompts = []
  backend = mockBackend({
    ...answersFor(workspace),
    check_profile_config: () => [],
    update_profile_config: ({ config: next }) => {
      workspace.profile = { ...workspace.profile, config: next as ProfileConfig }
      return workspace.profile
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open() {
  const view = renderApp('/settings/profile')
  await settled(view.client)
  await openProfilePart('Song')
  return view
}

async function saved(client: Awaited<ReturnType<typeof open>>['client']) {
  fireEvent.click(screen.getByRole('button', { name: en.editor.save }))
  await settled(client)
  const [last] = backend.argsOf('update_profile_config').slice(-1)
  return (last!.config as ProfileConfig).work_kinds[0]!
}

const drawn = (sketch: string) =>
  within(screen.getByRole('figure', { name: sketch }))
    .getAllByRole('listitem')
    .map((item) => item.textContent)

const shown = (tab: string) =>
  screen.getByRole('switch', { name: words.shown.replace('{{tab}}', tab) })

describe('the look of a kind', () => {
  it('is its glyph and its colour, each one press', async () => {
    const { client } = await open()
    const icons = screen.getByRole('group', { name: words.icon })
    fireEvent.click(within(icons).getByRole('button', { name: words.icons.radio }))
    const colours = screen.getByRole('group', { name: words.colour })
    expect(within(colours).getByRole('button', { name: words.colourNone })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    fireEvent.click(within(colours).getByRole('button', { name: '#0B68CB' }))
    const kind = await saved(client)
    expect(kind).toMatchObject({ icon: 'radio', colour: '#0B68CB' })
  })

  it('hides a tab, and says a work with something there keeps it', async () => {
    const { client } = await open()
    expect(drawn(words.sketch)).toContain(en.card.tab.score)
    expect(screen.queryByRole('figure', { name: words.kept })).toBeNull()

    fireEvent.click(shown(en.card.tab.score))
    expect(drawn(words.sketch)).not.toContain(en.card.tab.score)
    expect(drawn(words.kept)).toContain(en.card.tab.score)
    const kind = await saved(client)
    expect(kind.tabs).toContainEqual({ key: 'score', hidden: true })

    // Shown again, the kind says nothing of its tabs: it follows kilna's.
    fireEvent.click(shown(en.card.tab.score))
    expect((await saved(client)).tabs).toEqual([])
  })

  it('moves a tab with the keyboard, and the card follows', async () => {
    const { client } = await open()
    const history = shown(en.card.tab.history).closest('li')!
    fireEvent.keyDown(shown(en.card.tab.history), { key: 'ArrowUp', altKey: true })
    expect(history).toBeInTheDocument()
    const tabs = drawn(words.sketch)
    expect(tabs.indexOf(en.card.tab.history)).toBeLessThan(tabs.indexOf(en.card.tab.assistant))
    const kind = await saved(client)
    const keys = kind.tabs!.map((tab) => tab.key)
    expect(keys.indexOf('history')).toBe(keys.indexOf('assistant') - 1)
  })

  it('has no switch for the overview, where an empty card opens', async () => {
    await open()
    expect(screen.getByText(words.always)).toBeInTheDocument()
    expect(
      screen.queryByRole('switch', { name: words.shown.replace('{{tab}}', en.card.tab.overview) }),
    ).toBeNull()
  })
})
