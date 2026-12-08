import { describe, expect, it } from 'vitest'
import type { Batch, BatchItem, ItemState } from '@/lib/api/types'
import { batchedKeys, remaining, tally } from '@/lib/batches'

/*
 * What the window reads off a batch going (v0.178): how far it is, and
 * about how long the rest will take.
 */

const START = Date.parse('2026-12-08T10:00:00Z')

function item(key: string, state: ItemState): BatchItem {
  return { key, work_id: null, title: key, state, line: null, share: null, why: null }
}

function batch(...states: ItemState[]): Batch {
  return {
    id: 'b1',
    of: { kind: 'action', action: 'score' },
    started_at: new Date(START).toISOString(),
    items: states.map((state, index) => item(`score:w${String(index + 1)}`, state)),
  }
}

describe('a batch going', () => {
  it('counts what ended, failures among it, and leaves out what was stopped', () => {
    expect(tally(batch('done', 'failed', 'running', 'waiting', 'stopped'))).toEqual({
      ended: 2,
      failed: 1,
      total: 4,
    })
  })

  it('reckons the rest from the pace so far', () => {
    // Two of five ended in a minute: three more take about a minute and a half.
    const going = batch('done', 'done', 'running', 'waiting', 'waiting')
    expect(remaining(going, START + 60_000)).toBe(90_000)
  })

  it('says nothing of the rest before anything has ended, or once nothing is left', () => {
    expect(remaining(batch('running', 'waiting'), START + 60_000)).toBeNull()
    expect(remaining(batch('done', 'stopped'), START + 60_000)).toBeNull()
  })

  it('knows the keys of every item of every batch', () => {
    expect(batchedKeys([batch('running', 'waiting')])).toEqual(new Set(['score:w1', 'score:w2']))
  })
})
