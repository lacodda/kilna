import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The first start of a new machine (v0.129): the window welcomes the person
 * into the space kilna made - Claude Code, what the space is made of with a
 * demo or not, then the first work by hand.
 */

let backend: Backend
let workspace: Studio

let shaped = false

function welcomed(found: boolean) {
  shaped = false
  workspace = studio()
  const answers = answersFor(workspace)
  const current = answers.current_space!({}) as { space: Record<string, unknown> }
  backend = mockBackend({
    ...answers,
    current_space: () => ({ ...current, space: { ...current.space, welcome: true } }),
    assistant_status: () => ({
      available: found,
      version: found ? '2.4.0' : null,
      reason: found ? null : 'not found',
    }),
    welcome_space: () => {
      shaped = true
      return { ...current, space: { ...current.space, welcome: false } }
    },
    // The workspace answers as slowly once the space is shaped as the app
    // does live: a reset that emptied it drew the splash, and the welcome
    // went with it (v0.203).
    get_workspace: (args) =>
      shaped
        ? new Promise((done) => setTimeout(() => done(answers.get_workspace!(args)), 50))
        : answers.get_workspace!(args),
    seed_demo: () => ({ works: 7, notes: 4, releases: 2 }),
    // Kept, so the card it opens on finds it.
    create_work: ({ work }) => {
      const made = {
        ...workspace.works[0]!,
        ...(work as { title: string; kind: string }),
        id: 'w-first',
        current_version_id: null,
      }
      workspace.works.push(made)
      return made
    },
  })
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function welcome() {
  const view = renderApp('/dashboard')
  await settled(view.client)
  return screen.findByRole('dialog', { name: en.welcome.check.title })
}

describe('the welcome', () => {
  it('says whether Claude Code is here, and how to get it when it is not', async () => {
    welcomed(false)
    const dialog = await welcome()
    expect(await within(dialog).findByText(en.welcome.check.install)).toBeVisible()
  })

  it('makes the space as chosen, with a demo, and stops welcoming', async () => {
    welcomed(true)
    const dialog = await welcome()
    expect(await within(dialog).findByText(/Claude Code is here \(2\.4\.0\)/)).toBeVisible()
    fireEvent.click(within(dialog).getByRole('button', { name: en.welcome.next }))

    const shape = await screen.findByRole('dialog', { name: en.welcome.space.title })
    fireEvent.click(within(shape).getByRole('button', { name: en.spaces.kinds.blog }))
    fireEvent.change(within(shape).getByRole('textbox', { name: en.spaces.name }), {
      target: { value: 'Field Notes' },
    })
    fireEvent.click(within(shape).getByRole('checkbox', { name: en.welcome.space.demo }))
    fireEvent.click(within(shape).getByRole('button', { name: en.welcome.space.make }))

    await waitFor(() => expect(backend.argsOf('seed_demo')).toHaveLength(1))
    expect(backend.argsOf('welcome_space')[0]).toMatchObject({
      choice: { name: 'Field Notes', kind: 'blog' },
    })
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: en.welcome.space.title })).toBeNull(),
    )
  })

  it('makes the first work by hand when there is no demo', async () => {
    welcomed(true)
    const dialog = await welcome()
    const next = within(dialog).getByRole('button', { name: en.welcome.next })
    fireEvent.click(next)
    const shape = await screen.findByRole('dialog', { name: en.welcome.space.title })
    // Live of v0.203: the same button, turned into the space's submit while
    // its press was handled, made the space at once. A button of its own.
    expect(within(shape).getByRole('button', { name: en.welcome.space.make })).not.toBe(next)
    expect(backend.argsOf('welcome_space')).toEqual([])
    fireEvent.click(within(shape).getByRole('button', { name: en.welcome.space.make }))

    const first = await screen.findByRole('dialog', { name: en.welcome.first.title })
    fireEvent.change(within(first).getByRole('textbox', { name: en.welcome.first.titleLabel }), {
      target: { value: 'Harbour lights' },
    })
    fireEvent.click(within(first).getByRole('button', { name: en.welcome.first.make }))
    await waitFor(() =>
      expect(backend.argsOf('create_work')[0]).toMatchObject({
        work: { title: 'Harbour lights', kind: 'song' },
      }),
    )
    expect(backend.argsOf('seed_demo')).toEqual([])
    // Into the editor of its first lyric (v0.204), not onto its overview.
    // The card's own main, asked for each time: the dashboard's is gone.
    const lanes = await vi.waitFor(() =>
      within(screen.getByRole('main')).getByRole('group', { name: en.versions.lanes }),
    )
    expect(within(lanes).getByRole('button', { name: /^Lyrics/ })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
  })

  // 8105 (v0.203): the first work need not be of the space's first kind.
  it('makes the first work of the kind picked', async () => {
    welcomed(true)
    const dialog = await welcome()
    fireEvent.click(within(dialog).getByRole('button', { name: en.welcome.next }))
    const shape = await screen.findByRole('dialog', { name: en.welcome.space.title })
    fireEvent.click(within(shape).getByRole('button', { name: en.welcome.space.make }))

    const first = await screen.findByRole('dialog', { name: en.welcome.first.title })
    const kinds = within(first).getAllByRole('group', { name: en.works.kind }).at(-1)!
    expect(within(kinds).getByRole('button', { name: 'Song', pressed: true })).toBeVisible()
    fireEvent.click(within(kinds).getByRole('button', { name: 'Video' }))
    expect(within(kinds).getByRole('button', { name: 'Video', pressed: true })).toBeVisible()
    fireEvent.change(within(first).getByRole('textbox', { name: en.welcome.first.titleLabel }), {
      target: { value: 'Harbour lights' },
    })
    fireEvent.click(within(first).getByRole('button', { name: en.welcome.first.make }))
    await waitFor(() =>
      expect(backend.argsOf('create_work')[0]).toMatchObject({
        work: { title: 'Harbour lights', kind: 'video' },
      }),
    )
  })
})
