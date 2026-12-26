import { useQueries, type UseQueryResult } from '@tanstack/react-query'
import type { Place, Places } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'

const byWork = (kinds: UseQueryResult<Places>[]): ReadonlyMap<string, Place> =>
  new Map(kinds.flatMap((one) => (one.data?.works ?? []).map((place) => [place.work_id, place])))

/** Where the works of these kinds stand by the answers about pairs, by work. */
export const usePlaces = (kinds: readonly string[]): ReadonlyMap<string, Place> =>
  useQueries({ queries: kinds.map((kind) => queries.workPlaces(kind)), combine: byWork })
