import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { quietNotices } from '@/lib/api/notices'
import type { NoticeSource } from '@/lib/api/types'
import { NOTICE_SOURCES } from '@/lib/notices'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Checkbox } from '@/components/ui/checkbox'
import { FieldGroup } from '@/components/ui/field'

/**
 * What the bell tells of (v1.11): the sources of notices, ticked while they
 * are heard. The same answer the crossed-out bell on a line gives, written
 * the moment a box moves, and one for every space.
 */
export function NoticeSources() {
  const { t } = useTranslation()
  const quieted = useQuery(queries.quietedNotices()).data
  const set = useAppMutation({
    mutationFn: ({ source, quiet }: { source: NoticeSource; quiet: boolean }) =>
      quietNotices(source, quiet),
    refresh: [keys.quietedNotices],
    failure: 'notices.quietFailed',
  })
  return (
    <FieldGroup label={t('notices.settings')} help={t('notices.settingsHelp')}>
      <div className="flex flex-col gap-3">
        {NOTICE_SOURCES.map(({ group, sources }) => (
          <div key={group} className="flex flex-col gap-1.5">
            <p className="text-xs font-semibold text-dim">{t(`notices.group.${group}`)}</p>
            {sources.map((source) => (
              <Checkbox
                key={source}
                checked={quieted !== undefined && !quieted.includes(source)}
                disabled={quieted === undefined || set.isPending}
                onCheckedChange={(heard) => set.mutate({ source, quiet: !heard })}
              >
                {t(`notices.source.${source}`)}
              </Checkbox>
            ))}
          </div>
        ))}
      </div>
    </FieldGroup>
  )
}
