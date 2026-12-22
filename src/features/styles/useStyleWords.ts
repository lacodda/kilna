import { useTranslation } from 'react-i18next'
import type { StyleBrick, StyleType } from '@/lib/api/types'
import { facetKey } from '@/lib/facets'
import { say } from '@/lib/useProfile'

/**
 * What a style is filed under, in the window's words: its type, its family
 * and its facets - what a search finds it by beside its name (v1.6).
 */
export function useStyleWords(types: readonly StyleType[]) {
  const { t } = useTranslation()
  return (brick: StyleBrick): string[] => {
    const type = types.find((one) => one.key === brick.type_key)
    const family = type?.families?.find((one) => one.key === brick.family)
    return [
      ...(type === undefined ? [] : [say(type.label)]),
      ...(family === undefined ? [] : [say(family.label)]),
      ...(brick.facets ?? []).map((facet) => t(`styles.facets.values.${facetKey(facet)}`)),
    ]
  }
}
