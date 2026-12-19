import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { MemoryRouter } from 'react-router'
import { fireEvent, render, screen, within } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import type { Take } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend } from '@/test/backend'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import { TakesDialog } from '@/features/work/Takes'

/*
 * The takes a generator offered on a work (v0.155, FR-21 21.1 p.2), held
 * against the length the work is meant to play (v0.178) and waiting on the
 * work until one is kept or let go (v0.231): one only at its service says
 * what fetching it spends before it is pressed.
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

function take(label: string, over: Partial<Take> = {}): Take {
  return {
    id: `take-${label}`,
    profile_id: 'p',
    work_id: IDS.song,
    trial_id: null,
    plugin: 'kilna-plugin-suno',
    command: 'generate',
    position: 0,
    label,
    url: null,
    seconds: null,
    note: null,
    files: [],
    meta: {},
    fetch: null,
    cost: null,
    created_at: NOW,
    kept_at: null,
    ...over,
  }
}

function show(takes: Take[]) {
  const backend = mockBackend({
    ...answersFor(studio()),
    // As the backend reads it off a work whose length is `3:00`.
    work_takes: () => ({ takes, length: { seconds: 180, corridor: 45 } }),
    keep_take: ({ id }) => ({
      take: { ...takes.find((one) => one.id === id), kept_at: NOW },
      files: ['C:/Month/Harbour.mp3'],
      finished: 'C:/Month/Harbour.mp3',
      outside: null,
    }),
    dismiss_take: () => null,
  })
  render(
    <Providers client={createQueryClient()}>
      <MemoryRouter>
        <TakesDialog workId={IDS.song} onClose={() => undefined} />
      </MemoryRouter>
    </Providers>,
  )
  return backend
}

describe('the takes offered on a work', () => {
  it('says how far each take strays from the length the work is meant to play', async () => {
    show([take('Take 1', { seconds: 184 }), take('Take 2', { seconds: 120 })])

    expect(await screen.findByText('3:04 · +4 s from 3:00')).toBeInTheDocument()
    expect(screen.getByText('2:00 · -60 s from 3:00')).toBeInTheDocument()
  })

  it('marks a take inside the corridor apart from one outside it', async () => {
    show([take('Take 1', { seconds: 220 }), take('Take 2', { seconds: 230 })])

    // 40 s over is inside the ±45 s the matcher allows; 50 s is not.
    expect(await screen.findAllByRole('img', { name: "Fits the work's length" })).toHaveLength(1)
    expect(screen.getAllByRole('img', { name: "Strays from the work's length" })).toHaveLength(1)
  })

  it('gives a take that sounds a player, and a take with no sound none', async () => {
    show([
      take('Take 1', { files: ['C:/takes/one.mp3'], seconds: 184 }),
      take('Cover', { files: ['C:/takes/cover.png'] }),
    ])

    expect(await screen.findByRole('button', { name: 'Play “one.mp3”' })).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: /^Play/ })).toHaveLength(1)
  })

  it('says what fetching a take only at its service spends, and where it is heard', async () => {
    const backend = show([
      take('Take 1', {
        url: 'https://suno.com/song/abc',
        fetch: { clip: 'abc' },
        cost: { used: 1, left: null, limit: null, unit: 'downloads' },
      }),
    ])

    const row = await screen.findByRole('listitem', { name: 'Take 1' })
    expect(within(row).getByRole('button', { name: /Open suno\.com/ })).toBeInTheDocument()
    fireEvent.click(within(row).getByRole('button', { name: 'Fetch and keep · 1 downloads' }))
    await vi.waitFor(() => expect(backend.argsOf('keep_take')).toHaveLength(1))
    expect(backend.argsOf('keep_take')[0]).toMatchObject({ id: 'take-Take 1' })
  })

  // A work with no folder keeps the take, and the person is told where its
  // file is (v0.240).
  it('says where the file was left when the work has no folder to take it', async () => {
    const backend = show([take('Take 1', { files: ['C:/data/clip.mp3'] })])
    backend.answer('keep_take', () => ({
      take: take('Take 1', { kept_at: NOW }),
      files: ['C:/data/clip.mp3'],
      finished: null,
      outside: 'C:/data/clip.mp3',
    }))
    fireEvent.click(await screen.findByRole('button', { name: 'Keep' }))
    expect(
      await screen.findByText('Its file stays where the plugin left it: C:/data/clip.mp3'),
    ).toBeInTheDocument()
  })

  it('keeps no button on a take kept already, and lets a waiting one go', async () => {
    const backend = show([take('Take 1', { kept_at: NOW }), take('Take 2', { files: [] })])

    const kept = await screen.findByRole('listitem', { name: 'Take 1' })
    expect(within(kept).getByText('Kept')).toBeInTheDocument()
    expect(within(kept).queryByRole('button', { name: 'Keep' })).toBeNull()

    const waiting = screen.getByRole('listitem', { name: 'Take 2' })
    fireEvent.click(within(waiting).getByRole('button', { name: 'Let go' }))
    await vi.waitFor(() => expect(backend.argsOf('dismiss_take')).toHaveLength(1))
  })
})
