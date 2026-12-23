import { beforeEach, describe, expect, it } from 'vitest'
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MessageSquare, Shapes } from 'lucide-react'
import { closeDock, forgetDock, layDock, liesOver, openTool, toggleDock } from '@/lib/dock'
import { Dock } from '@/shell/Dock'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import '@/i18n'

/*
 * The dock (v1.29, ADR 0186): a tool stands beside the screen, not over it,
 * and neither loses what it held when the other is shown.
 */

const TOOLS = [
  { key: 'one', label: 'First', icon: MessageSquare, body: <textarea aria-label="Words" /> },
  { key: 'two', label: 'Second', icon: Shapes, body: <p>Shapes</p> },
]

const kept = () => JSON.parse(localStorage.getItem('kilna.dock') ?? 'null') as unknown

const draw = () =>
  render(
    <Dock tools={TOOLS}>
      <input aria-label="On the screen" />
    </Dock>,
  )

beforeEach(() => {
  localStorage.clear()
  forgetDock()
})

describe('the dock', () => {
  it('keeps what was typed in a tool while another is shown, or none', () => {
    draw()
    expect(screen.queryByRole('complementary')).toBeNull()

    act(() => openTool('one'))
    fireEvent.change(screen.getByRole('textbox', { name: 'Words' }), { target: { value: 'half' } })
    fireEvent.click(screen.getByRole('radio', { name: 'Second' }))
    expect(screen.getByRole('complementary', { name: 'Second' })).toBeVisible()
    expect(screen.getByText('Shapes')).toBeVisible()
    expect(screen.queryByRole('textbox', { name: 'Words' })).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: en.dock.close }))
    expect(screen.queryByRole('complementary')).toBeNull()
    act(() => openTool('one'))
    expect(screen.getByRole('textbox', { name: 'Words' })).toHaveValue('half')
  })

  it('takes the hand when it opens and gives it back when it is put away', () => {
    draw()
    const field = screen.getByRole('textbox', { name: 'On the screen' })
    field.focus()
    act(() => openTool('one'))
    expect(screen.getByRole('textbox', { name: 'Words' })).toHaveFocus()
    act(() => toggleDock())
    expect(field).toHaveFocus()
  })

  it('is at the next start as it was left: its tool, its width', () => {
    const { unmount } = draw()
    act(() => openTool('two'))
    const edge = screen.getByRole('separator', { name: en.dock.resize })
    fireEvent.keyDown(edge, { key: 'ArrowLeft' })
    expect(kept()).toEqual({ open: true, tool: 'two', width: 464 })
    for (let n = 0; n < 9; n += 1) fireEvent.keyDown(edge, { key: 'ArrowRight' })
    expect(kept()).toMatchObject({ width: 360 })
    unmount()

    forgetDock()
    draw()
    expect(screen.getByRole('complementary', { name: 'Second' })).toHaveStyle({ width: '360px' })
    // Only there: the hand stays where it is.
    expect(document.body).toHaveFocus()
  })

  it('lies over the screen only where there is no room for both', () => {
    expect(liesOver(1200, 440)).toBe(false)
    expect(liesOver(1100, 440)).toBe(true)
    expect(liesOver(0, 440)).toBe(false)

    draw()
    act(() => openTool('one'))
    const words = screen.getByRole('textbox', { name: 'Words' })
    fireEvent.keyDown(words, { key: 'Escape' })
    expect(screen.getByRole('complementary')).toBeVisible()
    act(() => layDock(true))
    fireEvent.keyDown(words, { key: 'Escape' })
    expect(screen.queryByRole('complementary')).toBeNull()
  })

  it('opens over any screen by its key, and leaves the screen as it was', async () => {
    mockBackend(answersFor(studio()))
    const { client } = renderApp('/dashboard')
    await settled(client)
    const area = document.querySelector('[data-screen-area]')

    fireEvent.keyDown(document.body, { key: 'j', code: 'KeyJ', ctrlKey: true })
    expect(await screen.findByRole('complementary', { name: en.assistant.title })).toBeVisible()
    expect(document.querySelector('[data-screen-area]')).toBe(area)
    // Ready to be asked, once the chats are read.
    const box = await screen.findByRole('textbox', { name: en.assistant.placeholder })
    await waitFor(() => expect(box).toHaveFocus())
    fireEvent.keyDown(document.body, { key: 'j', code: 'KeyJ', ctrlKey: true })
    expect(screen.queryByRole('complementary', { name: en.assistant.title })).toBeNull()
    act(() => closeDock())
  })
})
