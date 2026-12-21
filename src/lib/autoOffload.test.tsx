import { afterEach, describe, expect, it, vi } from 'vitest'
import { waitFor } from '@testing-library/react'
import type { CloudSend, FileStorage, OffloadRule } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, filesConfig, studio } from '@/test/workspace'

/*
 * The space's rules for the cloud, kept by themselves (v0.201): a minute
 * after the window opens, what they name goes up and leaves the disk. The
 * minute is the window's timer, taken from it here rather than waited out.
 */

afterEach(() => {
  vi.restoreAllMocks()
})

const RULE: OffloadRule = { statuses: [], after_days: 30, folders: ['raw'] }
const tally = (files: number, bytes: number) => ({ files, bytes })
const STORAGE: FileStorage = {
  root: true,
  here: tally(1, 2048),
  up: tally(0, 0),
  only_there: tally(0, 0),
  heaviest: [],
  offload: {
    works: [
      {
        work_id: 'w-1',
        title: 'Harbour lights',
        kind: 'video',
        files: [
          { path: 'D:\\media\\h\\raw\\take.wav', relative: 'raw/take.wav', size: 2048, up: false },
        ],
      },
    ],
    total: tally(1, 2048),
    to_send: tally(1, 2048),
  },
  disk: null,
}

function space(automatic: boolean) {
  const s = studio()
  s.profile.config = {
    ...s.profile.config,
    files: {
      ...filesConfig(),
      cloud: {
        plugin: 'kilna-plugin-mega',
        folder: '/kilna/Dawn Chorus',
        freed: 'recycleBin',
        rules: [RULE],
        automatic,
        sendNew: false,
        copies: { onDisk: 2, days: 30 },
      },
    },
  }
  return mockBackend({
    ...answersFor(s),
    storage_summary: () => STORAGE,
    cloud_send: () => ({ count: 1, bytes: 2048, skipped: [] }),
  })
}

/** The look the window waits a minute for, when it has put one off. */
const minuteOf = (timers: { mock: { calls: unknown[][] } }) =>
  timers.mock.calls.find((call) => call[1] === 60_000)?.[0] as (() => void) | undefined

describe('the rules kept by themselves (v0.201)', () => {
  it('frees what the rules name a minute after the window opens', async () => {
    const timers = vi.spyOn(window, 'setTimeout')
    const backend = space(true)
    const { client } = renderApp('/')
    await settled(client)
    await waitFor(() => expect(minuteOf(timers)).toBeDefined())
    expect(backend.argsOf('storage_summary'), 'nothing read before the minute').toHaveLength(0)

    minuteOf(timers)!()
    await waitFor(() => expect(backend.argsOf('cloud_send')).toHaveLength(1))
    const [{ request }] = backend.argsOf('cloud_send') as [{ request: CloudSend }]
    expect(request.paths).toEqual(['D:\\media\\h\\raw\\take.wav'])
    expect(request.free).toBe(true)
  })

  it('reads nothing while the space frees by hand', async () => {
    const timers = vi.spyOn(window, 'setTimeout')
    const backend = space(false)
    const { client } = renderApp('/')
    await settled(client)
    expect(minuteOf(timers)).toBeUndefined()
    expect(backend.argsOf('storage_summary')).toHaveLength(0)
  })
})
