import { afterEach, describe, expect, it, vi } from 'vitest'
import { waitFor } from '@testing-library/react'
import type { CloudSend, FileStorage, OffloadRule } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, filesConfig, studio } from '@/test/workspace'

/*
 * The space's rules for the cloud, kept by themselves (v0.201): when
 * the background says it is time (v1.13), what they name goes up and leaves
 * the disk.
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
  const due = [{ space_id: 'here', space: '', here: true, news: { kind: 'offload' } }]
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
    take_background_news: () => due.splice(0),
    cloud_send: () => ({ count: 1, bytes: 2048, skipped: [] }),
  })
}

describe('the rules kept by themselves (v0.201)', () => {
  it('frees what the rules name when it is time', async () => {
    const backend = space(true)
    renderApp('/')
    await waitFor(() => expect(backend.argsOf('cloud_send')).toHaveLength(1))
    const [{ request }] = backend.argsOf('cloud_send') as [{ request: CloudSend }]
    expect(request.paths).toEqual(['D:\\media\\h\\raw\\take.wav'])
    expect(request.free).toBe(true)
  })

  it('reads nothing while the space frees by hand', async () => {
    const backend = space(false)
    const { client } = renderApp('/')
    await waitFor(() => expect(backend.argsOf('take_background_news')).toHaveLength(1))
    await settled(client)
    expect(backend.argsOf('storage_summary')).toHaveLength(0)
  })
})
