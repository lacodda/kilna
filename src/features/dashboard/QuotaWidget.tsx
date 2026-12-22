import { useTranslation } from 'react-i18next'
import { PluginQuotas, useHasQuotas } from '@/components/PluginQuotas'
import { Nothing } from '@/features/dashboard/Nothing'
import { usePanelPlace } from '@/features/dashboard/panelFrame'
import { Widget } from '@/features/dashboard/Widget'

/**
 * What the plugins' services were spent this month (v0.178, FR-21 21.1):
 * a generator's downloads against what its plan allows, on the first
 * screen, where the next batch is decided. Absent while no plugin has
 * said what it spends - a frame around nothing would be noise - but while the
 * dashboard is being set up, when it has to be there to be moved.
 */
export function QuotaWidget() {
  const { t } = useTranslation()
  const some = useHasQuotas()
  const { tools } = usePanelPlace()
  if (!some && tools === null) return null
  return <Widget title={t('plugins.quotaTitle')}>{some ? <PluginQuotas /> : <Nothing />}</Widget>
}
