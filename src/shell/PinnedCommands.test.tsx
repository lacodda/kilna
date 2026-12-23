import { beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import { PINNED_MOST, forgetPinned, togglePinned } from '@/lib/pinned'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/* Commands pinned from the palette to the title bar (v1.30). */

beforeEach(() => {
  mockBackend(answersFor(studio()))
})

const bar = () => screen.queryByRole('group', { name: en.pinned.label })
const names = () =>
  within(bar()!)
    .getAllByRole('button')
    .map((one) => one.getAttribute('aria-label'))

const choose = async (button: string, item: string) => {
  fireEvent.contextMenu(within(bar()!).getByRole('button', { name: button }))
  const menu = await screen.findByRole('menu')
  fireEvent.click(within(menu).getByRole('menuitem', { name: item }))
}

describe('a pinned command', () => {
  it('is pinned from its row without being run, and run from the bar', async () => {
    const { client } = renderApp('/dashboard')
    await settled(client)
    expect(bar()).toBeNull()

    fireEvent.keyDown(document.body, { key: 'k', code: 'KeyK', ctrlKey: true })
    const row = await screen.findByRole('option', { name: new RegExp(en.assistant.open) })
    fireEvent.click(within(row).getByRole('button', { name: en.pinned.pin }))
    // Still in the palette, and nothing was opened.
    expect(within(row).getByRole('button', { name: en.pinned.unpin })).toBeInTheDocument()
    expect(screen.queryByRole('complementary', { name: en.assistant.title })).toBeNull()
    expect(localStorage.getItem('kilna.pinned')).toBe('["assistant"]')

    fireEvent.keyDown(screen.getByRole('combobox'), { key: 'Escape' })
    fireEvent.click(await vi.waitFor(() => within(bar()!).getByRole('button')))
    expect(await screen.findByRole('complementary', { name: en.assistant.title })).toBeVisible()
  })

  it('is moved and let go from its menu, past one that is not here now', async () => {
    localStorage.setItem('kilna.pinned', '["new","score","bringIn"]')
    forgetPinned()
    const { client } = renderApp('/dashboard')
    await settled(client)
    // The score is a work's: kept, and not drawn on the dashboard.
    expect(names()).toEqual([en.works.newTitle, en.search.action.bringIn])

    await choose(en.search.action.bringIn, en.pinned.left)
    expect(names()).toEqual([en.search.action.bringIn, en.works.newTitle])
    expect(localStorage.getItem('kilna.pinned')).toBe('["bringIn","score","new"]')

    await choose(en.works.newTitle, en.pinned.unpin)
    expect(names()).toEqual([en.search.action.bringIn])
  })

  it('of a work is there while the work is open', async () => {
    localStorage.setItem('kilna.pinned', '["score"]')
    forgetPinned()
    const { client } = renderApp(`/works/${IDS.song}`)
    await settled(client)
    expect(names()).toEqual([en.search.action.score.replace('{{title}}', 'Paper Lanterns')])
  })

  it('is refused when the bar is full, and never lost', () => {
    act(() => {
      for (let n = 0; n < PINNED_MOST; n += 1) togglePinned(`one-${n}`)
    })
    expect(togglePinned('another')).toBe(false)
    expect(togglePinned('one-0')).toBe(true)
    expect(togglePinned('another')).toBe(true)
  })
})
