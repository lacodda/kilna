import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { Notice } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The bell (v1.11): one list of what asks to be looked at, from every space,
 * and the menu's numbers read off the same list.
 */

const comments: Notice = {
  id: 'here:comments',
  source: 'comments',
  group: 'waiting',
  screen: 'comments',
  space_id: 'here',
  space: '',
  here: true,
  count: 5,
  fresh: 3,
  at: NOW,
  names: ['Harbour lights', 'Low tide', 'Salt'],
}
const cloud: Notice = {
  ...comments,
  id: 'here:cloud',
  source: 'cloud',
  group: 'failed',
  screen: 'settings',
  count: 2,
  fresh: 2,
  names: [],
}
const away: Notice = {
  ...comments,
  id: 'north:drafts',
  source: 'drafts',
  screen: 'canon',
  space_id: 'north',
  space: 'North coast',
  here: false,
  count: 1,
  fresh: 1,
  names: ['The keeper'],
  card_id: 'keeper',
}

let backend: Backend
let notices: Notice[]

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  localStorage.clear()
  notices = [comments, cloud, away]
  const answers = answersFor(studio())
  backend = mockBackend({
    ...answers,
    list_notices: () => notices,
    see_notices: ({ seen }) => {
      const ids = (seen as { id: string }[]).map((one) => one.id)
      notices = notices.map((one) => (ids.includes(one.id) ? { ...one, fresh: 0 } : one))
      return null
    },
    open_space: answers.current_space!,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open() {
  const view = renderApp('/dashboard')
  await settled(view.client)
  fireEvent.click(
    await screen.findByRole('button', { name: (name) => name.startsWith(en.notices.title) }),
  )
  const panel = await screen.findByRole('dialog', { name: en.notices.title })
  return { ...view, panel }
}

const press = async (view: { client: Parameters<typeof settled>[0] }, button: HTMLElement) => {
  await act(async () => fireEvent.click(button))
  await settled(view.client)
}

describe('the bell', () => {
  it('counts the lines nobody has seen, and the menu what is new on each screen', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    expect(
      screen.getByRole('button', { name: `${en.notices.title} 3` }),
      'lines, not things',
    ).toBeInTheDocument()
    expect(screen.getByRole('link', { name: `${en.nav.comments}3 new` })).toBeInTheDocument()
    // Settings has a dot: its news is of different kinds.
    // It says what the news is.
    expect(
      screen.getByRole('img', { name: '2 files did not get through to the cloud' }),
    ).toBeInTheDocument()
    // What another space has is said on the switcher, not on this menu.
    expect(screen.getByRole('link', { name: en.nav.canon })).toBeInTheDocument()
    expect(screen.getByTitle('1 more elsewhere')).toBeInTheDocument()
  })

  it('leads to where the thing is dealt with, and marks it seen up to what it said', async () => {
    const view = await open()
    const line = within(view.panel).getByRole('button', { name: /5 comments wait/ })
    expect(line).toHaveTextContent('Harbour lights, Low tide and 1 more')
    expect(line).toHaveTextContent('3 new')
    await press(view, line)
    expect(backend.argsOf('see_notices')).toEqual([{ seen: [{ id: comments.id, at: NOW }] }])
    expect(screen.getByRole('link', { name: en.nav.comments })).toHaveAttribute(
      'aria-current',
      'page',
    )
  })

  it('opens the space a notice is of, at the thing', async () => {
    const view = await open()
    await press(view, within(view.panel).getByRole('button', { name: /North coast/ }))
    expect(backend.argsOf('open_space')).toEqual([{ id: 'north' }])
    expect(screen.getByRole('link', { name: en.nav.canon })).toHaveAttribute('aria-current', 'page')
  })

  it('narrows by group and by space, and marks seen only what is listed', async () => {
    const view = await open()
    const { panel } = view
    await press(view, within(panel).getByRole('button', { name: /Went wrong/ }))
    expect(within(panel).queryByRole('button', { name: /comments wait/ })).toBeNull()
    await press(view, within(panel).getByRole('button', { name: en.notices.seeAll }))
    expect(backend.argsOf('see_notices')).toEqual([{ seen: [{ id: cloud.id, at: NOW }] }])
    // Seen, it stands: nobody sent the files yet.
    expect(within(panel).getByRole('button', { name: /2 files did not/ })).toBeInTheDocument()

    await press(view, within(panel).getByRole('button', { name: /^All/ }))
    await press(view, within(panel).getByRole('radio', { name: en.notices.here }))
    expect(within(panel).queryByRole('button', { name: /North coast/ })).toBeNull()
  })

  it('names what is new, and leads to where it is taken', async () => {
    const pack: Notice = {
      ...comments,
      id: 'here:packs:update',
      source: 'packs',
      group: 'news',
      screen: 'styles',
      kind: 'update',
      count: 1,
      fresh: 1,
      names: [{ en: 'Paper cuts', ru: 'Бумага' }],
    }
    notices = [comments, pack]
    const view = await open()
    await press(view, within(view.panel).getByRole('button', { name: /^New/ }))
    expect(within(view.panel).queryByRole('button', { name: /comments wait/ })).toBeNull()
    const line = within(view.panel).getByRole('button', { name: /1 pack has a newer version/ })
    expect(line).toHaveTextContent('Paper cuts')
    await press(view, line)
    expect(await screen.findByRole('dialog', { name: en.packs.title })).toBeInTheDocument()
  })

  it('silences a source from its line, and offers to hear it again', async () => {
    const view = await open()
    const line = within(view.panel)
      .getByRole('button', { name: /5 comments wait/ })
      .closest('li')!
    await press(view, within(line).getByRole('button', { name: en.notices.mute }))
    expect(backend.argsOf('quiet_notices')).toEqual([{ source: 'comments', quiet: true }])
    await press(view, await screen.findByRole('button', { name: en.notices.hearAgain }))
    expect(backend.argsOf('quiet_notices')[1]).toEqual({ source: 'comments', quiet: false })
  })

  it('turns a proposal down in the space it was made in', async () => {
    const proposal: Notice = {
      ...comments,
      id: 'here:proposals:m1',
      source: 'proposals',
      screen: 'proposals',
      kind: 'version',
      count: 1,
      fresh: 1,
      message_id: 'm1',
      chat_id: 'chat',
      work_id: IDS.song,
    }
    notices = [
      proposal,
      {
        ...proposal,
        id: 'north:proposals:m2',
        message_id: 'm2',
        space_id: 'north',
        here: false,
      },
    ]
    const view = await open()
    const down = within(view.panel).getAllByRole('button', { name: en.assistant.dismiss })
    expect(down).toHaveLength(2)
    await press(view, down[1]!)
    expect(backend.argsOf('dismiss_proposal')).toEqual([{ messageId: 'm2', space: 'north' }])
  })
})
