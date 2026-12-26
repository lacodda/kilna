import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { ProfileConfig } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { openProfilePart } from '@/test/profile'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What works of a kind have beside their text, edited in the window (v1.40):
 * the forms switched on and off, the words of a storyboard, the boards of a
 * conception, the fields of a release and the kinds of card.
 */

const words = en.editor.forms
let backend: Backend
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  workspace.profile.config.prompts = []
  backend = mockBackend({
    ...answersFor(workspace),
    check_profile_config: () => [],
    forms_held: () => ({
      video: { storyboard: 12, cover: 1, frame: 0, conception: 0, lab: 0 },
    }),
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

const wordOf = (label: string | { [language: string]: string | undefined }) =>
  typeof label === 'string' ? label : label.en!

const kindOf = (config: ProfileConfig, key: string) =>
  config.work_kinds.find((kind) => kind.key === key)!

async function open(part: string) {
  const view = renderApp('/settings/profile')
  await settled(view.client)
  await openProfilePart(part)
  return view
}

const openKind = (key: string) => open(wordOf(kindOf(workspace.profile.config, key).label))

async function saved(client: Awaited<ReturnType<typeof open>>['client']) {
  fireEvent.click(screen.getByRole('button', { name: en.editor.save }))
  await settled(client)
  const [last] = backend.argsOf('update_profile_config').slice(-1)
  return last!.config as ProfileConfig
}

function add(list: HTMLElement, label: string, key: string, button: string) {
  fireEvent.change(
    within(list).getByRole('textbox', { name: en.editor.keyOf.replace('{{list}}', label) }),
    { target: { value: key } },
  )
  fireEvent.click(within(list).getByRole('button', { name: button }))
}

describe('the forms of a kind of work', () => {
  it('switches a storyboard off, saying how many works keep theirs', async () => {
    const { client } = await openKind('video')
    const board = screen.getByRole('switch', { name: words.name.storyboard })
    expect(board).toBeChecked()
    expect(screen.queryByText(/12 works/)).toBeNull()
    fireEvent.click(board)
    expect(await screen.findByText(words.kept_other.replace('{{count}}', '12'))).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: en.editor.sceneBlocks })).toBeNull()

    const video = kindOf(await saved(client), 'video')
    expect([video.shot_types, video.layers, video.scene_blocks]).toEqual([[], [], []])
  })

  it('gives a kind a storyboard with the words the craft has', async () => {
    const { client } = await openKind('song')
    fireEvent.click(screen.getByRole('switch', { name: words.name.storyboard }))
    expect(screen.getByRole('group', { name: en.editor.sceneBlocks })).toBeInTheDocument()
    const config = await saved(client)
    expect(kindOf(config, 'song').scene_blocks).toEqual(kindOf(config, 'video').scene_blocks)
  })

  it('keeps one block to say what the picture shows', async () => {
    const { client } = await openKind('video')
    const blocks = kindOf(workspace.profile.config, 'video').scene_blocks!
    const other = blocks.find((block) => !block.picture)!
    fireEvent.click(
      screen.getByRole('switch', { name: words.pictureOf.replace('{{key}}', other.key) }),
    )
    const after = kindOf(await saved(client), 'video').scene_blocks!
    expect(after.filter((block) => block.picture).map((block) => block.key)).toEqual([other.key])
  })

  it('takes how long a scene lasts, the two ends never crossed', async () => {
    const { client } = await openKind('video')
    const longest = screen.getByRole('textbox', { name: words.longest })
    fireEvent.change(longest, { target: { value: '8' } })
    fireEvent.blur(longest)
    const shortest = screen.getByRole('textbox', { name: words.shortest })
    fireEvent.change(shortest, { target: { value: '2' } })
    fireEvent.blur(shortest)
    expect(kindOf(await saved(client), 'video').scene_seconds).toEqual({ min: 2, max: 8 })
  })

  it('adds a field to a release, of a type and required', async () => {
    const { client } = await openKind('video')
    const door = kindOf(workspace.profile.config, 'video').release_kinds![0]!
    const label = wordOf(door.label)
    const list = screen
      .getAllByRole('group', { name: label })
      .find((group) => within(group).queryByRole('button', { name: en.editor.addField }))!
    add(list, label, 'chapters', en.editor.addField)
    fireEvent.click(
      within(list).getByRole('switch', {
        name: en.editor.fieldRequiredOf.replace('{{key}}', 'chapters'),
      }),
    )
    const fields = kindOf(await saved(client), 'video').release_kinds![0]!.fields!
    expect(fields.at(-1)).toMatchObject({ key: 'chapters', type: 'line', required: true })
    expect(fields).toHaveLength((door.fields ?? []).length + 1)
  })

  it('adds a board, and takes one out of the conceptions that named it', async () => {
    const [board] = workspace.profile.config.boards!
    const { client } = await open(en.editor.part.craft)
    const list = screen.getByRole('group', { name: en.editor.boards.label })
    add(list, en.editor.boards.label, 'places', en.editor.boards.add)
    fireEvent.click(
      within(list).getByRole('button', {
        name: en.editor.remove.replace('{{key}}', board!.key),
      }),
    )
    const config = await saved(client)
    const added = config.boards!.find((one) => one.key === 'places')!
    expect(added.cards[0]!.fields).toHaveLength(1)
    expect(config.boards!.some((one) => one.key === board!.key)).toBe(false)
    expect(kindOf(config, 'song').conception!.boards).not.toContain(board!.key)
  })

  it('names a new kind of card, among the cards and not among the notes', async () => {
    const { client } = await open(en.editor.part.canon)
    const list = screen.getByRole('group', { name: en.editor.canon.kinds })
    add(list, en.editor.canon.kinds, 'ship', en.editor.canon.addKind)
    const before = workspace.profile.config.note_kinds!.map((kind) => kind.key)
    const after = (await saved(client)).note_kinds!
    expect(after.map((kind) => kind.key)).toEqual([...before, 'ship'])
    expect(after.at(-1)!.sections).toHaveLength(1)
  })
})
