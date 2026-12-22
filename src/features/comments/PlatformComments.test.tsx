import { describe, expect, it } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { Comment, Plugin } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Comments a publishing plugin reads off its platform (v0.228, ADR 0127):
 * the inbox reads them through the plugin the releases go out through, and
 * one read so can be answered there, on a press of its own. A comment typed
 * or pasted in is answered by hand, as before.
 */

const DEMO: Plugin = {
  executable: 'kilna-plugin-demo',
  path: 'C:/plugins/kilna-plugin-demo.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: {},
  manifest: {
    protocol_version: 1,
    name: 'demo',
    version: '0.1.0',
    description: null,
    descriptions: {},
    settings: [],
    commands: [],
    publish: { service: 'Demo', offers: ['check', 'comments', 'reply'] },
  },
}

const READ = en.comments.platform.open.replace('{{service}}', 'Demo')
const POST = en.comments.platform.post.replace('{{service}}', 'Demo')

/** A studio whose clips go out through the demo plugin, with `change` made
 *  to its one comment. */
function mount(change: Partial<Comment>): Backend {
  const workspace = studio()
  for (const kind of workspace.profile.config.work_kinds) {
    for (const door of kind.release_kinds ?? []) {
      if (door.key === 'youtube') door.publisher = DEMO.executable
    }
  }
  Object.assign(workspace.comments[0]!, change)
  return mockBackend({
    ...answersFor(workspace),
    list_plugins: () => [DEMO],
    read_comments: () => ({ releases: 1, new: 2, answered: 0, edited: 0, linked: 0, left: [] }),
    post_reply: () => ({ ...workspace.comments[0]!, state: 'posted' }),
  })
}

const READ_OFF = {
  source: DEMO.executable,
  remote_id: 'thread-1',
  url: 'https://example.com/watch?v=abc&lc=thread-1',
  reply: 'Thank you for watching.',
}

describe('comments read off a platform', () => {
  it('are read from the inbox through the plugin the releases go out through', async () => {
    const backend = mount({})
    renderApp('/comments')

    fireEvent.click(await screen.findByRole('button', { name: READ }))
    const dialog = await screen.findByRole('dialog')
    fireEvent.click(within(dialog).getByRole('button', { name: en.comments.platform.go }))

    expect(
      await within(dialog).findByText(en.comments.platform.new_other.replace('{{count}}', '2')),
    ).toBeInTheDocument()
    expect(backend.argsOf('read_comments')[0]).toMatchObject({ executable: DEMO.executable })
  })

  it('is answered there on a press, and opened where it was written', async () => {
    const backend = mount(READ_OFF)
    renderApp(`/comments/${IDS.comment}`)

    expect(
      await screen.findByRole('button', { name: en.comments.platform.openThere }),
    ).toBeInTheDocument()
    fireEvent.click(await screen.findByRole('button', { name: POST }))
    // Posted, it is out of kilna's hands: asked first, and said.
    const sure = await screen.findByRole('alertdialog')
    expect(sure).toHaveTextContent('kilna cannot take it back')
    expect(backend.argsOf('post_reply')).toEqual([])
    fireEvent.click(within(sure).getByRole('button', { name: POST }))

    await expect.poll(() => backend.argsOf('post_reply').length).toBe(1)
    expect(backend.argsOf('post_reply')[0]).toMatchObject({ id: IDS.comment, language: 'en' })
    // The answer as it stood was not changed first: nothing to keep.
    expect(backend.argsOf('update_comment')).toEqual([])
  })

  it('typed in, is answered by hand alone', async () => {
    mount({ reply: 'Thank you for watching.' })
    renderApp(`/comments/${IDS.comment}`)

    expect(await screen.findByRole('button', { name: en.comments.markPosted })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: POST })).toBeNull()
    expect(screen.queryByRole('button', { name: en.comments.platform.openThere })).toBeNull()
  })
})
