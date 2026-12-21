import { useQuery } from '@tanstack/react-query'
import { thumbSrc } from '@/lib/api/assets'
import { queries } from '@/lib/query/queries'

/**
 * The cover of every work that has one, as a URL the window may fetch.
 *
 * One query for the whole profile rather than one per work: the catalogue
 * draws two hundred rows, the calendar a month of chips, and asking per row
 * is the shape that made the predecessor's screens slow. A work with no
 * cover is simply absent from the map, and the gradient stands in.
 *
 * Each is the cover's small copy (v0.259, ADR 0154), `across` CSS pixels on
 * its longer side at most - the box it fills - never the original a screen
 * of forty covers would hold decoded.
 */
export function useCovers(across: number): Map<string, string> {
  const covers = useQuery(queries.covers())

  const found = new Map<string, string>()
  for (const [workId, path] of covers.data ?? []) found.set(workId, thumbSrc(path, across))
  return found
}

/** Where a work's cover lies on disk, for a place that does more with it than
 *  draw it: opens it large, copies it, hands it over as a file. */
export function useCoverPath(workId: string): string | undefined {
  return useQuery(queries.covers()).data?.find(([id]) => id === workId)?.[1]
}
