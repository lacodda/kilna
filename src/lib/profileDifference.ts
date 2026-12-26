import type { Label, ProfileConfig, ProfileDifference } from '@/lib/api/types'
import { diffLines } from '@/lib/diff'
import { changes, entryName, type FieldChange } from '@/lib/shippedOffer'
import { say } from '@/lib/useProfile'

/**
 * Reading what one profile says otherwise than another (v1.40, ADR 0212), in
 * the profile's own words: which list a thing is in, what it belongs to and
 * which of its fields differ.
 */

/** The list a thing is in and the entries it stands inside, outermost first:
 *  a field of a door of a kind of work is in `fields`, of the kind and the
 *  door. The names are read from the profile, or are the keys. */
export function placeOf(
  collection: string,
  configs: readonly ProfileConfig[],
): { list: string; of: string[] } {
  let here: unknown[] = [...configs]
  const of: string[] = []
  let list = ''
  for (const step of collection.split('/')) {
    const lists = here.filter((one) => Array.isArray(one)) as { key?: string; label?: Label }[][]
    if (lists.length > 0) {
      const entry = lists.flat().find((one) => one.key === step)
      of.push(entry?.label === undefined ? step : say(entry.label))
      here = lists.map((entries) => entries.find((one) => one.key === step))
    } else {
      list = step
      here = here.map((one) => (one as Record<string, unknown> | undefined)?.[step])
    }
  }
  return { list, of }
}

/** What a thing is called: its own name, or its key. */
export function calledIn(one: ProfileDifference): string {
  return entryName(one.now ?? one.was ?? {}, one.key)
}

/** The fields of a changed thing that read otherwise, as they were and as
 *  they are. */
export function fieldsOf(one: ProfileDifference): FieldChange[] {
  if (one.how !== 'changed') return []
  return changes(one.was ?? {}, one.now ?? {})
}

/** How many lines of a long text differ: the ones that come and the ones that
 *  go, a line rewritten counted once. */
export function linesOf(change: FieldChange): number {
  const lines = diffLines(change.mine, change.standard)
  const count = (kind: string) => lines.filter((line) => line.kind === kind).length
  return Math.max(count('added'), count('removed'))
}
