import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { queries } from '@/lib/query/queries'
import { loadRecent, type Recent } from '@/lib/recent'

/** A work opened lately, with what the catalogue says of it once it is read. */
export interface RecentWork extends Recent {
  kind?: string
}

/**
 * The works opened lately, newest first, as the catalogue has them now: one
 * renamed elsewhere under its new name, one deleted from a list left out. The
 * list itself is read once, as what draws it opens, so it does not shuffle
 * under the cursor.
 */
export function useRecentWorks(): RecentWork[] {
  const [recent] = useState(loadRecent)
  const rows = useQuery(queries.catalogue()).data
  if (rows === undefined) return recent
  const known = new Map(rows.map((row) => [row.work_id, row]))
  return recent.flatMap(({ id }) => {
    const row = known.get(id)
    return row === undefined ? [] : [{ id, title: row.title, kind: row.kind }]
  })
}
