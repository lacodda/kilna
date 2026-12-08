import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { MemoryRouter } from 'react-router'
import { render, screen } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend } from '@/test/backend'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import { PluginCandidates } from '@/features/work/PluginCandidates'

/*
 * The takes a generator offered, each held against the length the work is
 * meant to play (v0.158, FR-21 21.1 p.2), and heard before one is kept
 * (v0.178).
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

function show(candidates: Parameters<typeof PluginCandidates>[0]['candidates']) {
  mockBackend(answersFor(studio()))
  render(
    <Providers client={createQueryClient()}>
      <MemoryRouter>
        <PluginCandidates
          workId={IDS.song}
          candidates={candidates}
          // As the backend reads it off a work whose length is `3:00`.
          length={{ seconds: 180, corridor: 45 }}
          onClose={() => undefined}
        />
      </MemoryRouter>
    </Providers>,
  )
}

describe('the takes to choose from', () => {
  it('says how far each take strays from the length the work is meant to play', async () => {
    show([
      { label: 'Take 1', files: [], meta: {}, seconds: 184, note: null },
      { label: 'Take 2', files: [], meta: {}, seconds: 120, note: null },
    ])

    expect(await screen.findByText('184 s · +4 s from 3:00')).toBeInTheDocument()
    expect(screen.getByText('120 s · -60 s from 3:00')).toBeInTheDocument()
  })

  it('marks a take inside the corridor apart from one outside it', async () => {
    show([
      { label: 'Take 1', files: [], meta: {}, seconds: 220, note: null },
      { label: 'Take 2', files: [], meta: {}, seconds: 230, note: null },
    ])

    // 40 s over is inside the ±45 s the matcher allows; 50 s is not.
    expect(await screen.findAllByRole('img', { name: "Fits the work's length" })).toHaveLength(1)
    expect(screen.getAllByRole('img', { name: "Strays from the work's length" })).toHaveLength(1)
  })

  it('gives a take that sounds a player, and a take with no sound none', async () => {
    show([
      { label: 'Take 1', files: ['C:/takes/one.mp3'], meta: {}, seconds: 184, note: null },
      { label: 'Cover', files: ['C:/takes/cover.png'], meta: {}, seconds: null, note: null },
    ])

    expect(await screen.findByRole('button', { name: 'Play “one.mp3”' })).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: /^Play/ })).toHaveLength(1)
  })
})
