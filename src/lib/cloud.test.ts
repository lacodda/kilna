import { describe, expect, it } from 'vitest'
import type { Transfer } from '@/lib/api/types'
import { isGhost, withCloud } from '@/lib/cloud'
import type { FileEntry } from '@/lib/fileList'

const FOLDER = 'D:\\Media\\songs\\Harbour lights'

function entry(name: string, extra: Partial<FileEntry> = {}): FileEntry {
  return {
    key: name,
    name,
    path: `${FOLDER}\\${name}`,
    ending: name.split('.').pop() ?? '',
    category: 'other',
    place: '',
    roles: [],
    size: 10,
    lies: 'folder',
    relative: name,
    ...extra,
  }
}

describe("a work's files and the space's cloud", () => {
  it('finds a file by its place, whatever case and slashes Windows gives it', () => {
    const [marked] = withCloud(
      [entry('Mix.wav')],
      {
        on: true,
        marks: [
          {
            path: 'd:/media/SONGS/harbour lights/mix.WAV',
            relative: 'mix.WAV',
            size: 10,
            standing: 'up',
          },
        ],
      },
      [],
    )
    expect(marked?.cloud).toBe('up')
  })

  it('draws a freed file the work records as one in the cloud, not as one to look for', () => {
    const [cover, freed] = withCloud(
      [
        entry('cover.png', { roles: ['cover'] }),
        entry('take.mp4', { missing: true, roles: ['finished'] }),
      ],
      {
        on: true,
        marks: [
          {
            path: `${FOLDER}\\take.mp4`,
            relative: 'take.mp4',
            size: 10,
            standing: 'onlyThere',
            preview: 'C:/ws/media/cloud/1.jpg',
          },
        ],
      },
      [],
    )
    expect(cover?.cloud).toBeUndefined()
    expect(freed?.missing).toBeUndefined()
    expect(freed && isGhost(freed)).toBe(true)
    expect(freed?.roles).toEqual(['finished'])
    expect(freed?.preview).toBe('C:/ws/media/cloud/1.jpg')
  })

  it('stands a file only in the cloud where it was, with what is happening to it', () => {
    const coming: Transfer = {
      id: 't-1',
      written: 'songs/Harbour lights/clip/v1/take.mp4',
      direction: 'down',
      free: false,
      size: 99,
      state: 'running',
      share: 0.5,
      path: `${FOLDER}\\clip\\v1\\take.mp4`,
    }
    const drawn = withCloud(
      [entry('notes.md')],
      {
        on: true,
        marks: [
          {
            path: `${FOLDER}\\clip\\v1\\take.mp4`,
            relative: 'clip/v1/take.mp4',
            size: 99,
            standing: 'onlyThere',
          },
        ],
      },
      [coming],
    )
    expect(drawn).toHaveLength(2)
    const ghost = drawn[1]!
    expect(ghost).toMatchObject({
      name: 'take.mp4',
      place: 'clip/v1',
      category: 'video',
      size: 99,
      cloud: 'onlyThere',
      transfer: coming,
    })
  })
})
