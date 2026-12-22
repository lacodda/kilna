import { useCallback } from 'react'
import { useTranslation } from 'react-i18next'
import type { Character, ShelfView } from '@/lib/api/types'
import { UNSAID, type Company, type Grouping } from '@/lib/characters'

/** What a heading of the characters says, and which groups one is in. */
export function useGroupNames(by: Grouping, groups: readonly ShelfView[]) {
  const { t } = useTranslation()
  const nameOf = useCallback(
    ({ key }: Company): string => {
      switch (by) {
        case 'none':
          return t('characters.title')
        case 'group':
          return key === UNSAID
            ? t('characters.unsaid.group')
            : (groups.find((group) => group.id === key)?.name ?? key)
        case 'reach':
          return t(`characters.reachName.${key}`)
        default:
          return key === UNSAID ? t(`characters.unsaid.${by}`) : t(`characters.${by}Name.${key}`)
      }
    },
    [by, groups, t],
  )
  const groupsOf = useCallback(
    (one: Character) =>
      groups.filter((group) => one.groups.includes(group.id)).map((group) => group.name),
    [groups],
  )
  return { nameOf, groupsOf }
}
