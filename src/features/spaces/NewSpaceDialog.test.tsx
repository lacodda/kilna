import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { CurrentSpace, ListedProfile, ProfileRegistry, SpaceType } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A new space made of a profile somebody else wrote (v1.40, ADR 0213): the
 * registry is asked only when its list is opened, what the profile brings is
 * said before it is taken, and the skills in it can be read.
 */

const words = en.spaces.registry

const RAP: ListedProfile = {
  entry: {
    id: 'rap',
    version: 3,
    digest: 'aa',
    name: { en: 'Rap', ru: 'Рэп' },
    description: 'Verses of sixteen, a beat, features.',
    author: 'somebody',
    extends: 'music',
    kilna: '1.40',
    updated_at: '2026-08-12',
    document_url: 'profiles/rap.json',
  },
  fits: true,
  held: null,
}

const TYPE: SpaceType = {
  id: 'type-9',
  name: 'Rap',
  description: null,
  kind: 'music',
  work_kinds: 5,
  styles: 0,
  created_at: NOW,
  updated_at: NOW,
}

let backend: Backend
let registry: ProfileRegistry
let refuses: boolean

beforeEach(() => {
  refuses = false
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  const { config } = workspace.profile
  const skill = {
    key: 'syllables',
    label: 'Count the syllables',
    template: 'Count them in {role:lyrics}.',
    method: 'Bar by bar.',
    web: true,
  }
  registry = {
    address: 'https://github.com/lacodda/kilna-profiles',
    profiles: [
      RAP,
      { ...RAP, entry: { ...RAP.entry, id: 'far', name: 'From afar', kilna: '99.0' }, fits: false },
    ],
    state: { state: 'fresh' },
  }
  backend = mockBackend({
    ...answersFor(workspace),
    profile_registry: () => registry,
    set_profile_registry: () => {
      if (refuses) throw new Error('not an address')
      return null
    },
    registry_profile: () => ({
      entry: RAP.entry,
      work_kinds: 5,
      skills: 38,
      changes: [
        {
          id: 'prompts/syllables',
          collection: 'prompts',
          key: 'syllables',
          how: 'added',
          was: null,
          now: skill,
          after: null,
        },
        // One of kilna's own, offered for other kinds: nothing new in it to read.
        {
          id: 'prompts/critique',
          collection: 'prompts',
          key: 'critique',
          how: 'changed',
          was: { key: 'critique', template: 'Read it.', kinds: ['song'] },
          now: { key: 'critique', template: 'Read it.', kinds: ['song', 'audio'] },
          after: null,
        },
        {
          id: 'axes/flow',
          collection: 'axes',
          key: 'flow',
          how: 'added',
          was: null,
          now: { key: 'flow', label: 'Flow' },
          after: null,
        },
        {
          id: 'axes/melody',
          collection: 'axes',
          key: 'melody',
          how: 'removed',
          was: { key: 'melody', label: 'Melody' },
          now: null,
          after: null,
        },
      ],
      config: { ...config, prompts: [...config.prompts, skill] },
      styles: [{ label: 'Beats', count: 42 }],
    }),
    take_registry_profile: () => TYPE,
    create_space: () => {
      throw new Error('not opened in this test')
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open() {
  const view = renderApp('/settings/spaces')
  await settled(view.client)
  fireEvent.click(screen.getByRole('button', { name: en.spaces.new }))
  const dialog = await screen.findByRole('dialog', { name: en.spaces.newTitle })
  return { ...view, dialog }
}

async function openRegistry() {
  const view = await open()
  fireEvent.click(within(view.dialog).getByRole('radio', { name: en.spaces.sources.registry }))
  await within(view.dialog).findByRole('button', { name: 'Rap' })
  return view
}

describe('a space made of a craft', () => {
  it('is filled with the demo asked for, though the dialog is gone before it opens', async () => {
    const current = (answersFor(studio()).current_space as () => CurrentSpace)()
    const made = { ...current.space, id: 'space-9', name: 'Salt Road' }
    let opened: (space: CurrentSpace) => void = () => {}
    backend.answer('create_space', () => made)
    backend.answer('open_space', () => new Promise<CurrentSpace>((resolve) => (opened = resolve)))
    backend.answer('seed_demo', () => ({ works: 4, notes: 2, releases: 1 }))
    const { dialog, unmount } = await open()
    fireEvent.change(within(dialog).getByRole('textbox', { name: en.spaces.name }), {
      target: { value: 'Salt Road' },
    })
    fireEvent.click(within(dialog).getByRole('checkbox', { name: en.welcome.space.demo }))
    fireEvent.click(within(dialog).getByRole('button', { name: en.spaces.create }))
    await waitFor(() => expect(backend.argsOf('open_space')).toEqual([{ id: 'space-9' }]))

    // The window is drawn anew in the space it opens, this dialog with it.
    unmount()
    opened({ ...current, space: made })
    await waitFor(() => expect(backend.argsOf('seed_demo')).toHaveLength(1))
  })
})

describe('a space made of a profile from the registry', () => {
  it('opens on the name, and asks the registry only when its list is opened', async () => {
    const { dialog } = await open()
    await waitFor(() =>
      expect(within(dialog).getByRole('textbox', { name: en.spaces.name })).toHaveFocus(),
    )
    expect(backend.argsOf('profile_registry')).toHaveLength(0)
    fireEvent.click(within(dialog).getByRole('radio', { name: en.spaces.sources.registry }))
    expect(await within(dialog).findByRole('radio', { name: /· 2$/ })).toBeVisible()
    expect(backend.argsOf('profile_registry')).toHaveLength(1)
  })

  it('says what the profile brings, takes out and is made by', async () => {
    const { client, dialog } = await openRegistry()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Rap' }))
    await settled(client)
    const facts = within(dialog).getByRole('region', { name: 'Rap' })
    expect(facts).toHaveTextContent('version 3 · by somebody')
    expect(facts).toHaveTextContent('Studio: 5 kinds of work, 38 skills')
    expect(facts).toHaveTextContent('Skill: Count the syllables, critique · Axis: Flow')
    expect(facts).toHaveTextContent('Axis: Melody')
    expect(facts).toHaveTextContent('42 styles: Beats')
    expect(facts).toHaveTextContent('1 skill is not kilna’s')
  })

  it('lets the skills be read before they are taken', async () => {
    const { client, dialog } = await openRegistry()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Rap' }))
    await settled(client)
    fireEvent.click(within(dialog).getByRole('button', { name: words.read }))
    const reading = await screen.findByRole('dialog', { name: 'Skills of “Rap”' })
    expect(reading).toHaveTextContent('Count them in {role:lyrics}.')
    expect(reading).toHaveTextContent('Bar by bar.')
    expect(within(reading).getByText(words.web)).toBeVisible()
  })

  it('keeps the profile as a type and makes the space of it', async () => {
    const { client, dialog } = await openRegistry()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Rap' }))
    await settled(client)
    fireEvent.change(within(dialog).getByRole('textbox', { name: en.spaces.name }), {
      target: { value: 'Yard stories' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: en.spaces.create }))
    await settled(client)
    expect(backend.argsOf('take_registry_profile')).toEqual([{ id: 'rap', language: 'en' }])
    expect(backend.argsOf('create_space')).toEqual([
      {
        space: {
          name: 'Yard stories',
          kind: 'music',
          colour: null,
          mark: null,
          type_id: 'type-9',
        },
        folder: null,
      },
    ])
  })

  it('does not take one this kilna cannot read', async () => {
    const { client, dialog } = await openRegistry()
    fireEvent.click(within(dialog).getByRole('button', { name: 'From afar' }))
    await settled(client)
    expect(dialog).toHaveTextContent('needs kilna 99.0 or newer')
    fireEvent.change(within(dialog).getByRole('textbox', { name: en.spaces.name }), {
      target: { value: 'Yard stories' },
    })
    expect(within(dialog).getByRole('button', { name: en.spaces.create })).toBeDisabled()
    expect(backend.argsOf('registry_profile')).toHaveLength(0)
  })

  it('brings a type up to a newer version without making a space', async () => {
    const held = { type_id: TYPE.id, name: TYPE.name, version: 2, newer: true }
    registry = { ...registry, profiles: [{ ...RAP, held }] }
    const { client, dialog } = await openRegistry()
    expect(within(dialog).getByRole('button', { name: 'Rap' })).toHaveTextContent(words.newer)
    fireEvent.click(within(dialog).getByRole('button', { name: 'Rap' }))
    await settled(client)
    registry = {
      ...registry,
      profiles: [{ ...RAP, held: { ...held, version: 3, newer: false } }],
    }
    fireEvent.click(within(dialog).getByRole('button', { name: words.renewNow }))
    await settled(client)
    expect(backend.argsOf('take_registry_profile')).toHaveLength(1)
    expect(backend.argsOf('create_space')).toHaveLength(0)
    expect(dialog).toHaveTextContent('You have this version as the type “Rap”.')
  })

  it('says why a registry is not read, and reads another', async () => {
    registry = { ...registry, profiles: [], state: { state: 'failed', cause: 'HTTP 404' } }
    const { client, dialog } = await open()
    fireEvent.click(within(dialog).getByRole('radio', { name: en.spaces.sources.registry }))
    expect(await within(dialog).findByText(/HTTP 404/)).toBeVisible()
    fireEvent.click(within(dialog).getByRole('button', { name: words.change }))
    const asked = await screen.findByRole('dialog', { name: words.changeTitle })
    fireEvent.change(within(asked).getByRole('textbox', { name: words.addressLabel }), {
      target: { value: 'github.com/somebody/shelf' },
    })
    fireEvent.click(within(asked).getByRole('button', { name: words.changeConfirm }))
    await settled(client)
    expect(backend.argsOf('set_profile_registry')).toEqual([
      { address: 'github.com/somebody/shelf' },
    ])
    expect(backend.argsOf('profile_registry')).toHaveLength(2)
  })

  it('keeps an address that was refused, and opens with the one read now chosen', async () => {
    const { client, dialog } = await open()
    fireEvent.click(within(dialog).getByRole('radio', { name: en.spaces.sources.registry }))
    fireEvent.click(await within(dialog).findByRole('button', { name: words.change }))
    const asked = await screen.findByRole('dialog', { name: words.changeTitle })
    const field = within(asked).getByRole<HTMLInputElement>('textbox', { name: words.addressLabel })
    await waitFor(() => expect(field).toHaveFocus())
    expect(field.selectionStart).toBe(0)
    expect(field.selectionEnd).toBe(field.value.length)

    refuses = true
    fireEvent.change(field, { target: { value: 'somewhere else' } })
    fireEvent.click(within(asked).getByRole('button', { name: words.changeConfirm }))
    await settled(client)
    expect(screen.getByRole('dialog', { name: words.changeTitle })).toBeVisible()
    expect(field).toHaveValue('somewhere else')

    refuses = false
    fireEvent.click(within(asked).getByRole('button', { name: words.changeConfirm }))
    // It fades out first, for as long as the machine takes.
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: words.changeTitle })).toBeNull(),
    )
  })
})
