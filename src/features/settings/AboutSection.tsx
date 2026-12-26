import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { checkUpdate, diagnostics, diagnosticsText } from '@/lib/api/diagnostics'
import { openExternal } from '@/lib/link'
import type { UpdateCheck } from '@/lib/api/types'
import { formatTime } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { UpdateDialog } from '@/components/UpdateDialog'
import { FieldGroup } from '@/components/ui/field'
import { UpdateChannelField } from '@/features/settings/UpdateChannelField'

/** Where a problem is told: the project's issues. */
const ISSUES = 'https://github.com/lacodda/kilna/issues/new'

/**
 * About kilna (v0.162): which version this is and whether a newer one is out,
 * on which channel it is looked for (v1.38), and what to send when something
 * goes wrong - the version, the system, the assistant's CLI and the log's last
 * errors, copied as one text with the person's home written `~`. Nothing
 * leaves the machine unless a button says so, but for one thing: once a day
 * the project's public releases are asked whether a newer one is out (v1.12),
 * which the bell's settings switch off.
 */
export function AboutSection() {
  const { t } = useTranslation()
  const found = useQuery({ queryKey: ['diagnostics'], queryFn: diagnostics })

  const [updating, setUpdating] = useState(false)

  const channel = useQuery(queries.updateChannel()).data
  const check = useAppMutation<UpdateCheck, 'press' | 'channel'>({
    // Asked by a press it answers in words; asked because the channel was
    // changed, it only brings what is new there under the choice.
    mutationFn: () => checkUpdate(),
    // The newest stable is learnt on the way.
    refresh: [keys.updateChannel],
    failure: 'about.checkFailed',
    onSuccess: (update, asked) => {
      if (asked === 'channel') return
      if (update.latest === null)
        say.info(
          update.again_at === null
            ? t('about.cannotTell')
            : t('about.askedTooOften', { time: formatTime(update.again_at) }),
        )
      else if (update.newer) say.ok(t('about.newer', { version: update.latest }))
      // Off the alpha channel the newest given is older than this one.
      else if (channel?.early === true && channel.channel === 'stable')
        say.info(t('about.stays', { version: update.current, next: channel.next }))
      else say.ok(t('about.latest'))
    },
  })

  const copy = useAppMutation({
    mutationFn: async () => {
      await navigator.clipboard.writeText(await diagnosticsText())
    },
    failure: 'about.copyFailed',
    onSuccess: () => say.ok(t('about.copied')),
  })

  // What the daily look found stands here without a press (v1.12).
  const known = useQuery(queries.updates()).data?.find((one) => one.name === 'kilna')
  const update =
    check.data ?? (known === undefined ? undefined : { newer: true, latest: known.version })
  return (
    <section className="flex max-w-105 flex-col gap-4">
      <h3 className="caption">{t('about.title')}</h3>
      <FieldGroup label={t('about.version')}>
        <span className="flex items-center gap-2 font-mono text-sm">
          {found.data === undefined ? '…' : `kilna ${found.data.version}`}
          {channel?.early === true && (
            <Badge variant="info" className="font-sans">
              {t('about.early')}
            </Badge>
          )}
        </span>
        {found.data !== undefined && (
          <span className="text-xs text-dim">
            {[
              `${found.data.os} (${found.data.arch})`,
              found.data.webview === null ? null : `WebView ${found.data.webview}`,
              found.data.cli === null ? t('about.noCli') : `Claude Code ${found.data.cli}`,
            ]
              .filter((part) => part !== null)
              .join(' · ')}
          </span>
        )}
      </FieldGroup>
      <UpdateChannelField
        version={found.data?.version}
        onFollow={() => {
          // What the other channel had answered is no answer of this one.
          check.reset()
          check.mutate('channel')
        }}
      />
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" disabled={check.isPending} onClick={() => check.mutate('press')}>
          {t('about.check')}
        </Button>
        {update?.newer === true && (
          <Button size="sm" variant="primary" onClick={() => setUpdating(true)}>
            {t('update.see', { version: update.latest })}
          </Button>
        )}
      </div>
      <UpdateDialog open={updating} onOpenChange={setUpdating} />
      <FieldGroup label={t('about.problem')} help={t('about.problemHint')}>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" disabled={copy.isPending} onClick={() => copy.mutate()}>
            {t('about.copy')}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => void openExternal(ISSUES)}>
            {t('about.report')}
          </Button>
        </div>
      </FieldGroup>
    </section>
  )
}
