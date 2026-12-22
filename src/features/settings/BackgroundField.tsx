import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { setBackgroundSettings } from '@/lib/api/background'
import type { Background } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { FieldGroup } from '@/components/ui/field'
import { Switch } from '@/components/ui/switch'

/**
 * kilna with its window closed (v1.13): whether it stays behind the tray, and
 * whether it starts there with the system. The machine's, like the folder of
 * downloads: the same whatever space is open.
 */
export function BackgroundField() {
  const { t } = useTranslation()
  const kept = useQuery(queries.background()).data
  const keep = useAppMutation({
    mutationFn: ({ tray, autostart }: Background) =>
      setBackgroundSettings(tray, autostart ?? false),
    failure: 'background.failed',
    refresh: [keys.background],
  })
  if (kept === undefined) return null
  return (
    <FieldGroup label={t('background.title')} help={t('background.help')}>
      <div className="flex flex-col gap-2">
        <Switch
          checked={kept.tray}
          disabled={keep.isPending}
          onCheckedChange={(tray) => keep.mutate({ ...kept, tray })}
        >
          {t('background.tray')}
        </Switch>
        {/* Where the system cannot say, there is nothing to switch. */}
        {kept.autostart !== null && (
          <Switch
            checked={kept.autostart}
            disabled={keep.isPending}
            onCheckedChange={(autostart) => keep.mutate({ ...kept, autostart })}
          >
            {t('background.autostart')}
          </Switch>
        )}
      </div>
    </FieldGroup>
  )
}
