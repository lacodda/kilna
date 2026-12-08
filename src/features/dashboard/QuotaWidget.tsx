import { useTranslation } from 'react-i18next'
import { PluginQuotas, useHasQuotas } from '@/components/PluginQuotas'
import { Widget } from '@/features/dashboard/Widget'

/**
 * What the plugins' services were spent this month (v0.178, FR-21 21.1):
 * a generator's downloads against what its plan allows, on the first
 * screen, where the next batch is decided. Absent while no plugin has
 * said what it spends - a frame around nothing would be noise.
 */
export function QuotaWidget() {
  const { t } = useTranslation()
  if (!useHasQuotas()) return null
  return (
    <Widget title={t('plugins.quotaTitle')}>
      <PluginQuotas />
    </Widget>
  )
}
