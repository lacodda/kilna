import { createContext, useContext } from 'react'
import type { ProfileConfig } from '@/lib/api/types'
import { listAt, type Keyed } from '@/lib/profileBase'
import { stagesOf } from '@/lib/stages'

/** The profile the edited one stands on, for every list of the editor. */
export interface ProfileFooting {
  /** Null for a profile that grew from nothing kilna ships. */
  base: ProfileConfig | null
  /** Only what is not the base's is shown. */
  onlyOwn: boolean
}

export const FootingContext = createContext<ProfileFooting>({ base: null, onlyOwn: false })

export const useFooting = () => useContext(FootingContext)

/** The base's entries of a list, by the way to it; null where there is no
 *  base to read against, or the list says none. */
export function useBaseList<T extends Keyed>(at: string | undefined): readonly T[] | null {
  const { base } = useFooting()
  if (base === null || at === undefined) return null
  // The five stops are filled in where a profile leaves one out, as the
  // editor fills them.
  if (at === 'stages') return stagesOf(base) as unknown as readonly T[]
  return listAt(base, at) as readonly T[]
}
