import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import type { CommentsRead } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import type { Publisher } from '@/lib/publishers'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend, type Handler } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { ReadComments } from './ReadComments'

/*
 * What the audience wrote, read by the plugin the releases go out through
 * (v0.228, ADR 0127): nothing is read until the person says so, and what
 * was read is kept at once - said as what it changed.
 */

const DEMO: Publisher = {
  executable: 'kilna-plugin-demo',
  service: 'Demo',
  offers: ['check', 'comments', 'reply'],
}

const said = (text: string, count: number) => text.replace('{{count}}', String(count))

function mount(answers: Record<string, Handler>) {
  const workspace = studio()
  const backend = mockBackend({ ...answersFor(workspace), ...answers })
  const onClose = vi.fn()
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <ReadComments publisher={DEMO} onClose={onClose} />
      </ProfileContext.Provider>
    </Providers>,
  )
  return { backend, onClose }
}

describe('comments read through a plugin', () => {
  it('reads nothing until asked, then says what changed and what it could not read', async () => {
    const { backend } = mount({
      read_comments: () =>
        ({
          releases: 4,
          new: 3,
          answered: 1,
          edited: 0,
          linked: 2,
          left: [{ title: 'Noon', why: 'comments are turned off', release: 'r3' }],
          message: 'Read the pages: the allowance is spent.',
        }) satisfies CommentsRead,
    })

    expect(backend.argsOf('read_comments')).toEqual([])
    fireEvent.click(screen.getByRole('button', { name: en.comments.platform.go }))

    expect(
      await screen.findByText(
        [
          said(en.comments.platform.new_other, 3),
          said(en.comments.platform.answered_one, 1),
          said(en.comments.platform.linked_other, 2),
        ].join(' '),
      ),
    ).toBeInTheDocument()
    expect(screen.getByText('Read the pages: the allowance is spent.')).toBeInTheDocument()
    expect(screen.getByText('Noon')).toBeInTheDocument()
    expect(backend.argsOf('read_comments')[0]).toMatchObject({
      executable: DEMO.executable,
      language: 'en',
    })
    expect(screen.queryByRole('button', { name: en.comments.platform.go })).toBeNull()
  })

  it('says a read that changed nothing as that', async () => {
    mount({
      read_comments: () =>
        ({
          releases: 4,
          new: 0,
          answered: 0,
          edited: 0,
          linked: 0,
          left: [],
        }) satisfies CommentsRead,
    })

    fireEvent.click(screen.getByRole('button', { name: en.comments.platform.go }))

    expect(await screen.findByText(en.comments.platform.nothingNew)).toBeInTheDocument()
  })
})
