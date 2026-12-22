import { useTranslation } from 'react-i18next'

/** What a panel with nothing in it says while the dashboard is being set up:
 *  it would not be drawn at all otherwise, and could not be moved. */
export function Nothing() {
  const { t } = useTranslation()
  return <p className="text-sm text-faint">{t('dashboard.nothing')}</p>
}
