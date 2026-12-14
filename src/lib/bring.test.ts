import { describe, expect, it } from 'vitest'
import type { Asset, Twin } from '@/lib/api/types'
import { askedAbout, bringIn } from '@/lib/bring'

/*
 * Bringing files into a work one after another (v0.190): a file the space
 * already has is set aside with where it lies, and the rest go on; any other
 * failure stops the batch. Where the space asks (v0.191), what it asks about
 * is set apart from what is only said, and the person's answer is passed on.
 */

const asset = (id: string) => ({ id }) as Asset
const refused = (code: string, params: Record<string, unknown>) =>
  Promise.reject({ kind: 'refused', code, message: code, params })

describe('bringing files into a work', () => {
  it('sets aside what the work has, and brings in the rest', async () => {
    const brought = await bringIn(['a.png', 'b.png', 'c.png'], (source) =>
      source === 'b.png'
        ? refused('asset.alreadyThere', { name: 'images/b.png', path: 'D:\\w\\images\\b.png' })
        : Promise.resolve(asset(source)),
    )
    expect(brought.attached.map((one) => one.id)).toEqual(['a.png', 'c.png'])
    expect(brought.there).toEqual([
      {
        source: 'b.png',
        name: 'images/b.png',
        path: 'D:\\w\\images\\b.png',
        elsewhere: false,
        ask: false,
      },
    ])
  })

  it("tells a file of another work from one of this work's", async () => {
    const brought = await bringIn(['d.wav'], () =>
      refused('asset.alreadyInSpace', {
        name: 'songs/Dusk/d.wav',
        path: 'D:\\m\\songs\\Dusk\\d.wav',
        ask: true,
      }),
    )
    expect(brought.there).toEqual([
      {
        source: 'd.wav',
        name: 'songs/Dusk/d.wav',
        path: 'D:\\m\\songs\\Dusk\\d.wav',
        elsewhere: true,
        ask: true,
      },
    ])
  })

  it('passes the answer on to every file it brings', async () => {
    const asked: (Twin | undefined)[] = []
    await bringIn(
      ['a.png', 'b.png'],
      (source, twin) => {
        asked.push(twin)
        return Promise.resolve(asset(source))
      },
      'link',
    )
    expect(asked).toEqual(['link', 'link'])
  })

  it('sets apart what the space asks about from what is only said', async () => {
    const brought = await bringIn(['a.png', 'b.png', 'c.png'], (source) =>
      source === 'a.png'
        ? Promise.resolve(asset(source))
        : refused('asset.alreadyThere', { name: source, path: source, ask: source === 'c.png' }),
    )
    const { asked, told } = askedAbout(brought)
    expect(asked.map((one) => one.source)).toEqual(['c.png'])
    expect(told.attached.map((one) => one.id)).toEqual(['a.png'])
    expect(told.there.map((one) => one.source)).toEqual(['b.png'])
  })

  it('stops at any other failure', async () => {
    await expect(
      bringIn(['a.png', 'b.png'], () => refused('asset.copyFailed', { path: 'a.png' })),
    ).rejects.toMatchObject({ code: 'asset.copyFailed' })
  })
})
