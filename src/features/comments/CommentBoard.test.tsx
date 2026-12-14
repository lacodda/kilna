import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import type { Comment } from '@/lib/api/types'

/*
 * The inbox says where its comments are (v0.197).
 *
 * The owner's "Open" stood empty with "No comments yet" over sixty-one
 * answered ones, and the tabs carried no numbers: the comments looked gone.
 * The tabs count what each state holds, and an empty "Open" says every
 * comment has its answer, with the way to them.
 */

function inboxOf(comments: Comment[]) {
  const ws = studio()
  ws.comments = comments
  mockBackend({
    ...answersFor(ws),
    // The real listing: one state, or every state but the archive.
    list_comments: ({ filter }) => {
      const wanted = (filter ?? {}) as { state?: string | null }
      return ws.comments.filter((one) =>
        wanted.state == null ? one.state !== 'archived' : one.state === wanted.state,
      )
    },
  })
}

const base = (): Comment => studio().comments[0]!

describe('the comments inbox', () => {
  beforeEach(() => {
    const first = base()
    inboxOf([
      { ...first, state: 'posted', reply: 'Thank you.' },
      { ...first, id: 'answered-2', state: 'posted', reply: 'Glad it lands.' },
      { ...first, id: 'archived-1', state: 'archived' },
    ])
  })

  it('counts what each state holds on its tab', async () => {
    renderApp('/comments')

    expect(await screen.findByRole('radio', { name: `${en.comments.states.open} 0` })).toBeChecked()
    expect(
      screen.getByRole('radio', { name: `${en.comments.states.posted} 2` }),
    ).toBeInTheDocument()
    expect(
      screen.getByRole('radio', { name: `${en.comments.states.archived} 1` }),
    ).toBeInTheDocument()
  })

  it('says every comment is answered when none is open, and goes to them', async () => {
    renderApp('/comments')

    expect(await screen.findByText(en.comments.allAnswered)).toBeInTheDocument()
    expect(screen.getByText(en.comments.noneWaiting)).toBeInTheDocument()
    expect(screen.queryByText(en.comments.empty)).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: en.comments.showAnswered }))

    await waitFor(() =>
      expect(screen.getByRole('radio', { name: `${en.comments.states.posted} 2` })).toBeChecked(),
    )
    expect(await screen.findAllByText(base().body)).not.toHaveLength(0)
  })
})

describe('an inbox with nothing in it', () => {
  it('says there are no comments yet, and how they come in', async () => {
    inboxOf([])
    renderApp('/comments')

    expect(await screen.findByText(en.comments.empty)).toBeInTheDocument()
    expect(screen.queryByText(en.comments.allAnswered)).not.toBeInTheDocument()
  })
})
