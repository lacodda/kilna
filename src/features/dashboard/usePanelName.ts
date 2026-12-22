import { useTranslation } from 'react-i18next'
import { kindOf, WEEK } from '@/lib/panels'
import { labelOf, useProfile } from '@/lib/useProfile'

/** The captions the side panels already have, where they are not the
 *  dashboard's own. */
const ELSEWHERE: Record<string, string> = {
  findings: 'findings.title',
  notes: 'focus.title',
  quotas: 'plugins.quotaTitle',
  worked: 'analytics.worked',
}

/** What a panel is called: in the names of its buttons and among those that
 *  can be added. */
export function usePanelName(): (id: string) => string {
  const { t } = useTranslation()
  const { config } = useProfile()
  return (id) => {
    const kind = kindOf(id)
    if (kind !== null) return labelOf(config.work_kinds, kind)
    if (id === WEEK) return t('dashboard.week')
    return t(ELSEWHERE[id] ?? `dashboard.${id}`)
  }
}
