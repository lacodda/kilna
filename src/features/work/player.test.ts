import { describe, expect, it } from 'vitest'
import type { Asset, WorkFile, WorkFiles } from '@/lib/api/types'
import { clock } from '@/lib/player'
import { soundsOf } from '@/features/work/player'

const ASSET: Asset = {
  trial_id: null,
  id: 'a1',
  profile_id: 'p',
  work_id: 'w',
  release_id: null,
  kind: 'attachment',
  path: 'C:/ws/media/a1',
  label: null,
  original_name: 'demo.mp3',
  style_brick_id: null,
  note_id: null,
  canon_fact_id: null,
  size_bytes: 0,
  created_at: '2026-09-15T10:00:00Z',
}

const file = (path: string, extra: Partial<WorkFile> = {}): WorkFile => ({
  key: path,
  path,
  name: path.slice(path.lastIndexOf('/') + 1),
  lies: 'folder',
  size: 1,
  missing: false,
  roles: [],
  also: [],
  ...extra,
})

const FILES: WorkFiles = {
  folder: { state: 'found', files: [], truncated: false, file: { state: 'noRule' } },
  files: [
    file('D:/s/mix/v1/final.wav', {
      relative: 'mix/v1/final.wav',
      modified: '2026-10-01T10:00:00Z',
    }),
    file('D:/s/still.png', { relative: 'still.png', modified: '2026-10-02T10:00:00Z' }),
    file('D:/s/take.flac', { relative: 'take.flac' }),
    // Kept in the space's own copies, under the name it arrived with.
    file(ASSET.path, { key: 'a1', name: 'demo.mp3', lies: 'media', asset: ASSET }),
    // Its record lost it: nothing to play.
    file('D:/s/gone.wav', {
      relative: 'gone.wav',
      missing: true,
      modified: '2026-12-01T10:00:00Z',
    }),
  ],
  truncated: false,
}

describe("the card's sounds", () => {
  it('are the sounds of the work that are there, newest first, each saying where it lies', () => {
    expect(soundsOf(FILES, { top: '', media: 'attached' })).toEqual([
      { path: 'D:/s/mix/v1/final.wav', name: 'final.wav', where: 'mix/v1' },
      { path: 'C:/ws/media/a1', name: 'demo.mp3', where: 'attached' },
      // A file whose system gave no time goes last.
      { path: 'D:/s/take.flac', name: 'take.flac', where: '' },
    ])
    expect(soundsOf(undefined, { top: '', media: 'attached' })).toEqual([])
  })

  it('take in the ones only the cloud holds, after those that are here', () => {
    const away = (path: string, relative: string) => ({
      path,
      relative,
      size: 1,
      standing: 'onlyThere' as const,
    })
    const cloud = {
      on: true,
      marks: [
        // Attached once, its place freed since: not missing, but away.
        away('d:\\s\\gone.wav', 'gone.wav'),
        away('D:/s/mix/old.wav', 'mix/old.wav'),
        away('D:/s/clip.mp4', 'clip.mp4'),
        { ...away('D:/s/take.flac', 'take.flac'), standing: 'up' as const },
      ],
    }
    expect(soundsOf(FILES, { top: '', media: 'attached' }, cloud).slice(3)).toEqual([
      { path: 'd:\\s\\gone.wav', name: 'gone.wav', where: '', away: true },
      { path: 'D:/s/mix/old.wav', name: 'old.wav', where: 'mix', away: true },
    ])
  })

  it('tell the time the way a clock does', () => {
    expect(clock(0)).toBe('0:00')
    expect(clock(187.9)).toBe('3:07')
    expect(clock(3765)).toBe('1:02:45')
    expect(clock(-4)).toBe('0:00')
  })
})
