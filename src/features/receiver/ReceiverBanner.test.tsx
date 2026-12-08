import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import type { ArmedReceiver, ReceiverFound } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend } from '@/test/backend'
import { furtherRole, leftOf, ReceiverBanner } from '@/features/receiver/ReceiverBanner'

/*
 * The armed receiver above every screen (v0.156, FR-21 21.2): what waits,
 * how long is left, put down on a press, and every file that arrives, moved
 * in on a press - the first as what was waited for, the next as takes
 * (v0.177).
 */

const ARMED: ArmedReceiver = {
  arming: 7,
  work_id: 'w1',
  title: 'Dawn',
  role: 'final_audio',
  folder: 'C:/Downloads',
  until: '2030-01-01T10:15:00Z',
  minutes: 15,
}

const FOUND: ReceiverFound = {
  arming: 7,
  work_id: 'w1',
  title: 'Dawn',
  role: 'final_audio',
  path: 'C:/Downloads/suno-7f3a.mp3',
  name: 'suno-7f3a.mp3',
  taken: null,
}

const SECOND: ReceiverFound = {
  ...FOUND,
  path: 'C:/Downloads/suno-9b1c.mp3',
  name: 'suno-9b1c.mp3',
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date('2030-01-01T10:00:00Z'))
})

afterEach(() => {
  vi.useRealTimers()
})

function mount(armed: ArmedReceiver | null) {
  const backend = mockBackend({
    armed_receiver: () => armed,
    disarm_receiver: () => null,
    take_received: () => ({
      path: 'C:/media/songs/w1/Dawn.mp3',
      relative: 'Dawn.mp3',
      finished: true,
      asset_id: null,
    }),
  })
  render(
    <Providers client={createQueryClient()}>
      <ReceiverBanner />
    </Providers>,
  )
  return backend
}

describe('the receiver bar', () => {
  it('says what waits for which work and how long is left, and puts it down on a press', async () => {
    const backend = mount(ARMED)

    expect(
      await screen.findByText('Waiting for the track for “Dawn” in Downloads.'),
    ).toBeInTheDocument()
    expect(screen.getByText('15:00 left of 15 min')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(backend.argsOf('disarm_receiver')).toHaveLength(1))
  })

  it('says nothing while nothing waits', async () => {
    const backend = mount(null)
    await waitFor(() => expect(backend.argsOf('armed_receiver')).toHaveLength(1))
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('asks before moving in what arrived, and moves it in on a press', async () => {
    const backend = mount(ARMED)
    await screen.findByText(/Waiting for the track/)

    await act(() => emit('receiver-found', FOUND))
    expect(
      await screen.findByText('“suno-7f3a.mp3” arrived: the track for “Dawn”?'),
    ).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Move it in' }))

    await waitFor(() => expect(backend.argsOf('take_received')).toHaveLength(1))
    expect(backend.argsOf('take_received')[0]).toEqual({
      workId: 'w1',
      role: 'final_audio',
      path: 'C:/Downloads/suno-7f3a.mp3',
    })
  })

  // Wish 8226 p.2-p.3: a generator saves two takes of one prompt - the
  // first moved in is the track, the next a take; one turned down is let be
  // and the wait goes on.
  it('takes every file of one wait, the first as the track and the next as a take', async () => {
    const backend = mount(ARMED)
    await screen.findByText(/Waiting for the track/)

    await act(() => emit('receiver-found', FOUND))
    await act(() => emit('receiver-found', SECOND))
    expect(
      await screen.findByText('“suno-9b1c.mp3” arrived: the track for “Dawn”?'),
    ).toBeInTheDocument()

    fireEvent.click(screen.getAllByRole('button', { name: 'Move it in' })[0]!)
    await waitFor(() => expect(backend.argsOf('take_received')).toHaveLength(1))
    expect(
      await screen.findByText('“suno-9b1c.mp3” arrived: a take for “Dawn”?'),
    ).toBeInTheDocument()
    expect(screen.getByText('Waiting for a take for “Dawn” in Downloads.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Done' })).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Not this one' }))
    await waitFor(() => expect(screen.queryByText(/suno-9b1c/)).toBeNull())
    expect(screen.getByText(/Waiting for a take/)).toBeInTheDocument()
    expect(backend.argsOf('disarm_receiver')).toHaveLength(0)
    expect(backend.argsOf('take_received')[0]).toMatchObject({ role: 'final_audio' })
  })

  it('names the role of a further file and counts down the wait', () => {
    expect(furtherRole('final_audio')).toBe('candidate_audio')
    expect(furtherRole('final_cover')).toBe('candidate_cover')
    expect(furtherRole('video')).toBe('video')
    expect(leftOf('2030-01-01T10:15:00Z', Date.parse('2030-01-01T10:00:30Z'), 15)).toBe('14:30')
    expect(leftOf('2030-01-01T10:15:00Z', Date.parse('2030-01-01T11:00:00Z'), 15)).toBe('0:00')
    expect(leftOf('2030-01-01T10:15:00Z', Date.parse('2030-01-01T09:59:00Z'), 15)).toBe('15:00')
  })
})
