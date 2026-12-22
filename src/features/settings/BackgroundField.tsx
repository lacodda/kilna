import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { setBackgroundSettings } from '@/lib/api/background'
import type { Background } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { FieldGroup } from '@/components/ui/field'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Switch } from '@/components/ui/switch'
import { TimeField } from '@/components/ui/time-field'

/** How often comments may be read, in minutes; nought is never. */
const EVERY = [0, 30, 60, 180]
/** How many messages the system is given an hour; nought is no limit. */
const MESSAGES = [5, 10, 20, 0]
const NIGHT = { from: '23:00', to: '08:00' }

/**
 * kilna with its window closed (v1.13): whether it stays behind the tray,
 * whether it starts there with the system, how often it reads the audience's
 * comments and the hours it lets be (v1.14). The machine's, like the folder
 * of downloads: the same whatever space is open.
 */
export function BackgroundField() {
  const { t } = useTranslation()
  const kept = useQuery(queries.background()).data
  const keep = useAppMutation({
    mutationFn: setBackgroundSettings,
    failure: 'background.failed',
    refresh: [keys.background],
  })
  if (kept === undefined) return null
  const set = (change: Partial<Background>) => keep.mutate({ ...kept, ...change })
  const { quiet } = kept

  const hour = (end: 'from' | 'to') => (
    <TimeField
      className="w-24"
      aria-label={t(`background.quiet.${end}`)}
      value={quiet?.[end] ?? null}
      onValueChange={(value) => {
        if (quiet !== null && value !== null) set({ quiet: { ...quiet, [end]: value } })
      }}
    />
  )

  return (
    <>
      <FieldGroup label={t('background.title')} help={t('background.help')}>
        <div className="flex flex-col gap-2">
          <Switch
            checked={kept.tray}
            disabled={keep.isPending}
            onCheckedChange={(tray) => set({ tray })}
          >
            {t('background.tray')}
          </Switch>
          {/* Where the system cannot say, there is nothing to switch. */}
          {kept.autostart !== null && (
            <Switch
              checked={kept.autostart}
              disabled={keep.isPending}
              onCheckedChange={(autostart) => set({ autostart })}
            >
              {t('background.autostart')}
            </Switch>
          )}
        </div>
      </FieldGroup>
      <FieldGroup label={t('background.comments')} help={t('background.commentsHelp')}>
        <SegmentedControl
          aria-label={t('background.comments')}
          value={String(kept.comments)}
          onValueChange={(next) => set({ comments: Number(next) })}
        >
          {EVERY.map((minutes) => (
            <Segment key={minutes} value={String(minutes)}>
              {t(`background.every.${minutes}`)}
            </Segment>
          ))}
        </SegmentedControl>
      </FieldGroup>
      <FieldGroup label={t('background.quiet.title')} help={t('background.quiet.help')}>
        <div className="flex min-h-9 flex-wrap items-center gap-2">
          <Switch
            checked={quiet !== null}
            disabled={keep.isPending}
            onCheckedChange={(on) => set({ quiet: on ? NIGHT : null })}
          >
            {t('background.quiet.keep')}
          </Switch>
          {quiet !== null && (
            <>
              {hour('from')}
              <span aria-hidden className="text-dim">
                -
              </span>
              {hour('to')}
            </>
          )}
        </div>
      </FieldGroup>
      <FieldGroup label={t('background.messages')} help={t('background.messagesHelp')}>
        <SegmentedControl
          aria-label={t('background.messages')}
          value={String(kept.messages)}
          onValueChange={(next) => set({ messages: Number(next) })}
        >
          {MESSAGES.map((count) => (
            <Segment key={count} value={String(count)}>
              {count === 0 ? t('background.noLimit') : count}
            </Segment>
          ))}
        </SegmentedControl>
      </FieldGroup>
    </>
  )
}
