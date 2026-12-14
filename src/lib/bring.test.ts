import { describe, expect, it } from 'vitest'
import type { Asset } from '@/lib/api/types'
import { bringIn } from '@/lib/bring'

/*
 * Bringing files into a work one after another (v0.190): a file the work
 * already has is set aside with where it lies, and the rest go on; any other
 * failure stops the batch.
 */

const asset = (id: string) => ({ id }) as Asset
const refused = (code: string, params: Record<string, string>) =>
  Promise.reject({ kind: 'refused', code, message: code, params })

describe('bringing files into a work', () => {
  it('sets aside what the work has, and brings in the rest', async () => {
    const brought = await bringIn(['a.png', 'b.png', 'c.png'], (source) =>
      source === 'b.png'
        ? refused('asset.alreadyThere', { name: 'images/b.png', path: 'D:\\w\\images\\b.png' })
        : Promise.resolve(asset(source)),
    )
    expect(brought.attached.map((one) => one.id)).toEqual(['a.png', 'c.png'])
    expect(brought.there).toEqual([{ name: 'images/b.png', path: 'D:\\w\\images\\b.png' }])
  })

  it('stops at any other failure', async () => {
    await expect(
      bringIn(['a.png', 'b.png'], () => refused('asset.copyFailed', { path: 'a.png' })),
    ).rejects.toMatchObject({ code: 'asset.copyFailed' })
  })
})
