import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { BaseChoice, FollowedType, ProfileConfig } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { openProfilePart } from '@/test/profile'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The profile against the one it stands on (v1.40, ADR 0209): each row says
 * whose it is, goes back to the base with a press, and the profile is stood
 * on another base in one move.
 */

const words = en.editor.base
let backend: Backend
let workspace: Studio
let base: ProfileConfig
let choices: BaseChoice[]
let follows: FollowedType | null

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  const { config } = workspace.profile
  config.work_kinds = config.work_kinds.slice(0, 1)
  config.prompts = []
  config.work_kinds[0]!.axes = ['hook', 'words', 'risk'].map((key) => ({
    key,
    label: key,
    weight: 1,
    scale: 10,
    kind: 'scale' as const,
  }))
  base = structuredClone(config)
  // What the owner did: a weight, an axis of their own, an axis taken out.
  const [hook, text] = config.work_kinds[0]!.axes!
  config.work_kinds[0]!.axes = [{ ...hook!, weight: 3 }, text!, { ...text!, key: 'flow' }]
  follows = null
  choices = [
    choice('music', { current: true }),
    choice('poetry', { brings: ['Poem'], drops: ['Clip'], brings_actions: 4, drops_actions: 9 }),
    choice('blog', { stranded: ['Song'] }),
    choice('podcast'),
  ]
  backend = mockBackend({
    ...answersFor(workspace),
    check_profile_config: () => [],
    pin_profile_type: () => null,
    take_profile_type: () => workspace.profile,
    profile_base: () => ({ key: 'music', name: 'Music', config: base, follows }),
    profile_bases: () => choices,
    change_profile_base: ({ key }) => ({ ...workspace.profile, key: key as string }),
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

function choice(key: string, over: Partial<BaseChoice> = {}): BaseChoice {
  return {
    key,
    name: key,
    description: '',
    current: false,
    stranded: [],
    brings: [],
    drops: [],
    brings_actions: 0,
    drops_actions: 0,
    ...over,
  }
}

async function open() {
  const view = renderApp('/settings/profile')
  await settled(view.client)
  await openProfilePart('Song')
  return view
}

/** The rows of the scale: each by its key, as they read. */
const rowOf = (key: string) => {
  const code = screen.getAllByText(key, { selector: 'code' }).at(0)
  return code!.closest('li')!
}

async function saved(client: Awaited<ReturnType<typeof open>>['client']) {
  fireEvent.click(screen.getByRole('button', { name: en.editor.save }))
  await settled(client)
  const [last] = backend.argsOf('update_profile_config').slice(-1)
  return (last!.config as ProfileConfig).work_kinds[0]!.axes!
}

const backOf = (key: string) => words.backOf.replace('{{key}}', key)

describe('the profile against its base', () => {
  it('says of each row whose it is, and what the base has instead', async () => {
    await open()
    expect(within(rowOf('hook')).getByText(words.own)).toBeInTheDocument()
    expect(rowOf('hook')).toHaveTextContent('in the base: weight 1')
    expect(within(rowOf('words')).getByText(words.base)).toBeInTheDocument()
    expect(within(rowOf('flow')).getByText(words.added)).toBeInTheDocument()
    expect(within(rowOf('risk')).getByText(words.gone)).toBeInTheDocument()
  })

  it('puts a row back as the base has it, and returns one taken out', async () => {
    const { client } = await open()
    fireEvent.click(screen.getByRole('button', { name: backOf('hook') }))
    fireEvent.click(screen.getByRole('button', { name: words.returnOf.replace('{{key}}', 'risk') }))
    // Said before it is saved: the draft is what is compared.
    expect(within(rowOf('hook')).getByText(words.base)).toBeInTheDocument()
    const axes = await saved(client)
    expect(axes.map((axis) => [axis.key, axis.weight])).toEqual([
      ['hook', 1],
      ['words', 1],
      ['risk', 1],
      ['flow', 1],
    ])
  })

  it('shows only what is one’s own, and nothing to add there', async () => {
    await open()
    fireEvent.click(screen.getByRole('radio', { name: 'Only yours · 3' }))
    expect(screen.queryByText('words', { selector: 'code' })).toBeNull()
    expect(rowOf('hook')).toBeInTheDocument()
    expect(rowOf('risk')).toBeInTheDocument()
    // A list with nothing of one's own is not there at all.
    expect(screen.queryByText(en.editor.tiers)).toBeNull()
    expect(screen.queryByRole('button', { name: en.editor.addAxis })).toBeNull()
  })

  it('stands on another base, having said what that does', async () => {
    const { client } = await open()
    fireEvent.click(screen.getByRole('button', { name: words.change }))
    const dialog = await screen.findByRole('dialog', { name: words.changeTitle })
    const poetry = await within(dialog).findByRole('radio', { name: /Poetry/ })
    expect(dialog).toHaveTextContent('adds: Poem')
    expect(dialog).toHaveTextContent('takes away: Clip')
    // A base that would change nothing says so, not "0 more, 0 fewer".
    expect(within(dialog).getByRole('radio', { name: /Podcast/ })).toBeInTheDocument()
    expect(dialog).toHaveTextContent('the same kinds and skills')
    expect(dialog).not.toHaveTextContent('0 more')
    // A base without a kind the space has works of cannot be chosen.
    const blog = within(dialog).getByRole('radio', { name: /Blog/ })
    expect(blog).toHaveAttribute('aria-disabled', 'true')
    expect(dialog).toHaveTextContent('There are works of kinds it does not have: Song')

    const confirm = within(dialog).getByRole('button', { name: words.confirm })
    expect(confirm).toBeDisabled()
    fireEvent.click(poetry)
    fireEvent.click(confirm)
    await settled(client)
    expect(backend.argsOf('change_profile_base')).toEqual([
      expect.objectContaining({ key: 'poetry' }),
    ])
    expect(screen.queryByRole('dialog', { name: words.changeTitle })).toBeNull()
  })

  it('stands on a type of one’s own by the type, not by what it is over', async () => {
    choices.unshift(choice('music', { type_id: 'type-1', name: 'Night Shift' }))
    const { client } = await open()
    fireEvent.click(screen.getByRole('button', { name: words.change }))
    const dialog = await screen.findByRole('dialog', { name: words.changeTitle })
    fireEvent.click(await within(dialog).findByRole('radio', { name: /Night Shift/ }))
    fireEvent.click(within(dialog).getByRole('button', { name: words.confirm }))
    await settled(client)
    expect(backend.argsOf('change_profile_base')).toEqual([
      expect.objectContaining({ key: 'music', typeId: 'type-1' }),
    ])
  })

  it('names the type it follows, and stops following it', async () => {
    follows = { id: 'type-1', name: 'Night Shift', pinned: false, waits: false, gone: false }
    const { client } = await open()
    expect(screen.getByText('Stands on: Night Shift, over Studio')).toBeVisible()
    expect(screen.queryByRole('button', { name: words.take })).toBeNull()
    const keepUp = screen.getByRole('switch', { name: words.keepUp })
    expect(keepUp).toBeChecked()
    fireEvent.click(keepUp)
    await settled(client)
    expect(backend.argsOf('pin_profile_type')).toEqual([{ id: workspace.profile.id, pinned: true }])
  })

  it('takes what the type has when the space did not take it by itself', async () => {
    follows = { id: 'type-1', name: 'Night Shift', pinned: true, waits: true, gone: false }
    const { client } = await open()
    expect(screen.getByRole('switch', { name: words.keepUp })).not.toBeChecked()
    fireEvent.click(screen.getByRole('button', { name: words.take }))
    await settled(client)
    expect(backend.argsOf('take_profile_type')).toHaveLength(1)
  })

  it('says of a type that is gone that it is, and offers nothing of it', async () => {
    follows = { id: 'type-1', name: 'Night Shift', pinned: false, waits: false, gone: true }
    await open()
    expect(screen.getByText(words.typeGone)).toBeVisible()
    expect(screen.queryByRole('switch', { name: words.keepUp })).toBeNull()
    expect(screen.queryByRole('button', { name: /Renew the type/ })).toBeNull()
  })

  it('asks for the changes to be saved before the base is another', async () => {
    await open()
    fireEvent.click(screen.getByRole('button', { name: backOf('hook') }))
    expect(screen.getByRole('button', { name: words.change })).toBeDisabled()
  })

  it('says nothing of a base where there is none', async () => {
    backend = mockBackend({ ...answersFor(workspace), check_profile_config: () => [] })
    await open()
    expect(screen.getByText(words.none)).toBeInTheDocument()
    expect(screen.queryByText(words.base)).toBeNull()
    expect(screen.queryByRole('radio', { name: words.all })).toBeNull()
  })
})
