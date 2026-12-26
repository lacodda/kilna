import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { ProfileDifference, SpaceOfType, SpaceType, TypeRenewal } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A type renewed from the open space (v1.40, ADR 0212): what goes in, thing
 * by thing, and what it is to the spaces made of the type.
 */

const words = en.spaces.renew

const TYPE: SpaceType = {
  id: 'type-1',
  name: 'Night Shift',
  description: null,
  kind: 'music',
  work_kinds: 5,
  styles: 0,
  created_at: '2026-08-10T08:00:00.000Z',
  updated_at: '2026-08-10T08:00:00.000Z',
}

const difference = (over: Partial<ProfileDifference>): ProfileDifference => ({
  id: `${over.collection}:${over.key}`,
  collection: '',
  key: '',
  how: 'changed',
  was: null,
  now: null,
  after: null,
  ...over,
})

const space = (over: Partial<SpaceOfType>): SpaceOfType => ({
  id: 'space-1',
  name: 'North shore',
  kind: 'music',
  colour: null,
  mark: null,
  open: false,
  pinned: false,
  own: 0,
  ...over,
})

let backend: Backend
let renewal: TypeRenewal
let kind: string

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  kind = 'music'
  renewal = {
    type: TYPE,
    changes: [
      difference({
        collection: 'work_kinds/song/statuses',
        key: 'demo',
        how: 'added',
        now: { key: 'demo', label: 'Demo recorded' },
        after: 'Draft',
      }),
      difference({
        collection: 'work_kinds/song/axes',
        key: 'hook',
        was: { key: 'hook', label: 'Hook', weight: 25 },
        now: { key: 'hook', label: 'Hook', weight: 30 },
      }),
      difference({
        collection: 'prompts',
        key: 'critique',
        was: { key: 'critique', label: 'Critique', method: 'Read it.\nJudge it.' },
        now: { key: 'critique', label: 'Critique', method: 'Read it.\nWeigh it.\nSay it.' },
      }),
      difference({
        collection: 'work_kinds/song/statuses',
        key: 'later',
        how: 'removed',
        was: { key: 'later', label: 'Put off' },
      }),
    ],
    styles: {
      was: 0,
      count: 9,
      of: [
        { label: 'Voices', count: 6 },
        { label: 'Lights', count: 3 },
      ],
      bytes: 18 * 1024 * 1024,
      changed: true,
    },
    spaces: [
      space({}),
      space({ id: 'space-2', name: 'Midnight air', own: 2 }),
      space({ id: 'space-3', name: 'Old harbour', pinned: true }),
    ],
  }
  backend = mockBackend({
    ...answersFor(studio()),
    list_space_types: () => [{ ...TYPE, kind }],
    space_type_renewal: () => renewal,
    renew_space_type: () => TYPE,
    take_back_space_type: () => TYPE,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const menuOf = en.spaces.typeActions.replace('{{name}}', TYPE.name)

async function open() {
  const view = renderApp('/settings/spaces')
  await settled(view.client)
  fireEvent.click(screen.getByRole('button', { name: menuOf }))
  fireEvent.click(await screen.findByRole('menuitem', { name: words.action }))
  const dialog = await screen.findByRole('dialog', { name: 'Renew the type “Night Shift”' })
  await settled(view.client)
  return { ...view, dialog }
}

const box = (dialog: HTMLElement, name: RegExp) => within(dialog).getByRole('checkbox', { name })

describe('renewing a type', () => {
  it('says each difference in the profile’s own words', async () => {
    const { dialog } = await open()
    expect(dialog).toHaveTextContent('5 things read otherwise here')
    expect(box(dialog, /Status “Demo recorded”/)).toBeChecked()
    expect(dialog).toHaveTextContent('after “Draft”')
    expect(dialog).toHaveTextContent('Axis “Hook”')
    expect(dialog).toHaveTextContent('Weight: 25 → 30')
    expect(dialog).toHaveTextContent('Method: 2 lines')
    expect(dialog).toHaveTextContent('Status “Put off”')
    expect(dialog).toHaveTextContent('Styles: 9 bricks')
    expect(dialog).toHaveTextContent('Voices: 6, Lights: 3')
  })

  it('shows a long text line by line when asked', async () => {
    const { dialog } = await open()
    expect(dialog).not.toHaveTextContent('Weigh it.')
    fireEvent.click(within(dialog).getByRole('button', { name: words.showText }))
    expect(dialog).toHaveTextContent('Weigh it.')
  })

  it('says what it is to every space made of the type', async () => {
    const { dialog } = await open()
    const made = within(dialog).getByRole('region', { name: words.madeOfIt })
    const [first, second, third] = within(made).getAllByRole('listitem')
    expect(first).toHaveTextContent('no changes of its own')
    expect(first).toHaveTextContent(words.willRenew)
    expect(second).toHaveTextContent('2 changes of its own')
    expect(third).toHaveTextContent(words.pinned)
  })

  it('writes only what is ticked, and can be taken back', async () => {
    const { client, dialog } = await open()
    fireEvent.click(box(dialog, /Hook/))
    fireEvent.click(box(dialog, /Styles/))
    fireEvent.click(within(dialog).getByRole('button', { name: words.confirm }))
    await settled(client)
    expect(backend.argsOf('renew_space_type')).toEqual([
      {
        id: 'type-1',
        picked: [
          'work_kinds/song/statuses:demo',
          'prompts:critique',
          'work_kinds/song/statuses:later',
        ],
        styles: false,
      },
    ])
    fireEvent.click(await screen.findByRole('button', { name: en.toast.undo }))
    await settled(client)
    expect(backend.argsOf('take_back_space_type')).toEqual([{ id: 'type-1' }])
  })

  it('has nothing to write with every tick off', async () => {
    const { dialog } = await open()
    fireEvent.click(within(dialog).getByRole('button', { name: words.none }))
    expect(box(dialog, /Hook/)).not.toBeChecked()
    expect(within(dialog).getByRole('button', { name: words.confirm })).toBeDisabled()
    fireEvent.click(within(dialog).getByRole('button', { name: words.all }))
    expect(box(dialog, /Hook/)).toBeChecked()
  })

  it('says so when the type has it all already', async () => {
    renewal = {
      ...renewal,
      changes: [],
      styles: { was: 9, count: 9, of: [], bytes: 0, changed: false },
    }
    const { dialog } = await open()
    expect(dialog).toHaveTextContent(words.nothing)
  })

  it('is not offered from a space of another craft', async () => {
    kind = 'novel'
    const { client } = renderApp('/settings/spaces')
    await settled(client)
    fireEvent.click(screen.getByRole('button', { name: menuOf }))
    expect(await screen.findByRole('menuitem', { name: en.spaces.deleteType })).toBeVisible()
    expect(screen.queryByRole('menuitem', { name: words.action })).toBeNull()
  })
})
