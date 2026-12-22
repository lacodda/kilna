import { describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor } from '@testing-library/react'
import type { Background } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'

/** The settings of the background, kept as the backend keeps them. */
function opened(kept: Partial<Background> = {}) {
  let now: Background = {
    tray: true,
    autostart: false,
    comments: 60,
    quiet: null,
    messages: 10,
    ...kept,
  }
  const backend = mockBackend({
    ...answersFor(studio()),
    background_settings: () => now,
    set_background_settings: ({ wanted }) => (now = wanted as Background),
  })
  renderApp('/settings?section=general')
  return backend
}

describe('what kilna does by itself (v1.14)', () => {
  it('reads comments as often as it is told, and never when told never', async () => {
    const backend = opened()
    expect(await screen.findByRole('radio', { name: 'Every hour' })).toBeChecked()
    fireEvent.click(screen.getByRole('radio', { name: 'Never' }))
    await waitFor(() =>
      expect(backend.argsOf('set_background_settings').at(-1)).toEqual({
        wanted: { tray: true, autostart: false, comments: 0, quiet: null, messages: 10 },
      }),
    )
  })

  it('keeps quiet hours, a night to begin with, each end its own', async () => {
    const backend = opened()
    expect(screen.queryByRole('textbox', { name: 'From' })).toBeNull()
    fireEvent.click(await screen.findByRole('switch', { name: 'Keep them' }))
    const from = await screen.findByRole('textbox', { name: 'From' })
    fireEvent.focus(from)
    fireEvent.change(from, { target: { value: '22:30' } })
    fireEvent.blur(from)
    await waitFor(() =>
      expect(backend.argsOf('set_background_settings').at(-1)).toEqual({
        wanted: {
          tray: true,
          autostart: false,
          comments: 60,
          quiet: { from: '22:30', to: '08:00' },
          messages: 10,
        },
      }),
    )
  })
})
