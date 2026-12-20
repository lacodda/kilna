import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { screen } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { tallIn } from '@/features/calendar/ReleaseLine'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'

/*
 * The picture at the head of a chip (v0.246): as tall as the chip and at every
 * width of it, where it was a square of fourteen pixels on wide chips only.
 */

let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  localStorage.clear()
  workspace = studio()
  workspace.releases.find((r) => r.id === IDS.youtube)!.scheduled_at = '2026-09-17'
  workspace.releases.find((r) => r.id === IDS.audioRelease)!.scheduled_at = '2026-09-18'
  mockBackend({
    ...answersFor(workspace),
    list_covers: () => [[IDS.video, 'C:/studio/files/clip.png']],
    work_plans: () => [],
  })
})

afterEach(() => {
  vi.useRealTimers()
})

const chip = (id: string) => document.querySelector<HTMLElement>(`[data-release-id="${id}"]`)!

describe("a chip's cover", () => {
  it('heads the chip of a work that has one, whatever the width of the chip', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    await screen.findByRole('grid')

    const cover = chip(IDS.youtube).querySelector('[data-cover]')
    expect(cover).not.toBeNull()
    // Never kept for the wide chips alone: a month on a small window is where
    // two songs are told apart by it.
    expect(cover!.className).not.toMatch(/\bhidden\b/)
  })

  it('leaves the room to the title where the work has none', async () => {
    const { client } = renderApp('/calendar')
    await settled(client)
    await screen.findByRole('grid')

    expect(chip(IDS.audioRelease)).not.toBeNull()
    expect(chip(IDS.audioRelease).querySelector('[data-cover]')).toBeNull()
  })
})

describe("a chip's height", () => {
  it('is the tallest that leaves every chip of the day its place', () => {
    // A day of a month on a window of 800 pixels, and on one of 1040.
    expect(tallIn(92, 1, false)).toBe('big')
    expect(tallIn(92, 2, false)).toBe('roomy')
    expect(tallIn(92, 3, false)).toBe('line')
    expect(tallIn(146, 2, false)).toBe('big')
    // The line that names a closed day takes its part first.
    expect(tallIn(91, 1, true)).toBe('roomy')
    // Nothing is measured yet: the grid's own line, which always fits.
    expect(tallIn(0, 1, false)).toBe('line')
  })
})
