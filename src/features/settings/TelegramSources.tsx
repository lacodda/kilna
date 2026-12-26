import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { setTelegramSources } from '@/lib/api/telegram'
import type { NoticeSource, TelegramSources as Sources, TelegramState } from '@/lib/api/types'
import { NOTICE_SOURCES } from '@/lib/notices'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Switch } from '@/components/ui/switch'

/**
 * What goes to the phone: the kinds of the bell, chosen for the phone alone,
 * and what the bell has no line for. Kept the moment a switch moves.
 */
export function TelegramSources({ chosen }: { chosen: Sources }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const set = useAppMutation({
    mutationFn: setTelegramSources,
    failure: 'telegram.sources.failed',
    onSuccess: (sources) =>
      client.setQueryData<TelegramState>(keys.telegram, (bot) => bot && { ...bot, sources }),
  })
  const choose = (source: NoticeSource, on: boolean) =>
    set.mutate({
      ...chosen,
      notices: on ? [...chosen.notices, source] : chosen.notices.filter((one) => one !== source),
    })

  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-3">
      {NOTICE_SOURCES.map(({ group, sources }) => (
        <Group key={group} name={t(`notices.group.${group}`)}>
          {sources.map((source) => (
            <Switch
              key={source}
              checked={chosen.notices.includes(source)}
              disabled={set.isPending}
              onCheckedChange={(on) => choose(source, on)}
            >
              {t(`notices.source.${source}`)}
            </Switch>
          ))}
        </Group>
      ))}
      <Group name={t('telegram.sources.others')}>
        <Switch
          checked={chosen.went_out}
          disabled={set.isPending}
          onCheckedChange={(went_out) => set.mutate({ ...chosen, went_out })}
        >
          {t('telegram.sources.wentOut')}
        </Switch>
      </Group>
    </div>
  )
}

function Group({ name, children }: { name: string; children: React.ReactNode }) {
  return (
    <div role="group" aria-label={name} className="flex flex-col gap-1.5">
      <p className="text-xs font-semibold text-dim">{name}</p>
      {children}
    </div>
  )
}
