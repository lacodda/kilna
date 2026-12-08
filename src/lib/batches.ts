import type { Batch } from '@/lib/api/types'

/*
 * A batch going (v0.178): many runs asked for in one gesture, followed as
 * one by the backend item by item. What the window reads off it is counted
 * here, once, for the dashboard's "Running now", the plugin batch's dialog
 * and the comments screen alike.
 */

/** How far a batch is. */
export interface Tally {
  /** Items that ended, done or failed. */
  ended: number
  failed: number
  /** Items that count: everything but what was stopped before it got
   *  anywhere - dropped from the line, stopped by hand. */
  total: number
}

export function tally(batch: Batch): Tally {
  let ended = 0
  let failed = 0
  let stopped = 0
  for (const item of batch.items) {
    if (item.state === 'done') ended += 1
    else if (item.state === 'failed') {
      ended += 1
      failed += 1
    } else if (item.state === 'stopped') stopped += 1
  }
  return { ended, failed, total: batch.items.length - stopped }
}

/**
 * How many milliseconds the rest of a batch will take, reckoned from how
 * long the items that ended took since it was asked for - its pace, runs
 * in parallel included. Null until one has ended, since a pace of nothing
 * would be invented, and when nothing is left.
 */
export function remaining(batch: Batch, now: number): number | null {
  const { ended, total } = tally(batch)
  const left = total - ended
  const since = Date.parse(batch.started_at)
  if (ended === 0 || left <= 0 || Number.isNaN(since)) return null
  const elapsed = now - since
  if (elapsed <= 0) return null
  return (elapsed / ended) * left
}

/** The items of a batch by the keys they go under: what is said of them as
 *  part of it, and not one by one. */
export function batchedKeys(batches: readonly Batch[]): Set<string> {
  return new Set(batches.flatMap((batch) => batch.items.map((item) => item.key)))
}
