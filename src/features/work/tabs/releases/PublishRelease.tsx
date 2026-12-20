import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Send, Square } from 'lucide-react'
import { cancelPlugin, onPluginProgress } from '@/lib/api/plugins'
import { publishRelease, releaseStep } from '@/lib/api/publish'
import type { Published, ScheduledRelease, StudioItem } from '@/lib/api/types'
import { sayReason } from '@/lib/errors'
import { formatWeekday } from '@/lib/format'
import { nameOf } from '@/lib/media'
import { today } from '@/lib/month'
import { stoppedBy } from '@/lib/publishers'
import { missing } from '@/lib/readiness'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel, useProfile, vocabularyOf } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { GoingWithout } from '@/components/GoingWithout'
import { Button } from '@/components/ui/button'
import { Copyable } from '@/components/ui/copyable'
import { KeyValue, KeyValueRow } from '@/components/ui/key-value'
import { Progress } from '@/components/ui/progress'
import { PublishStopped } from '@/features/releases/PublishStopped'
import { StudioPack } from '@/features/releases/StudioPack'

interface Props {
  release: ScheduledRelease
}

/** How far a run has gone, as the plugin says it. */
interface Going {
  run: string
  share: number | null
  message: string | null
}

/**
 * A release put out through the plugin its door names (v0.224, ADR 0124):
 * the door says which plugin, the plugin which platform, and the window
 * names neither.
 *
 * Nothing shows for a door put out by hand, or for a release that is out. A
 * door whose plugin is not here, or cannot run, says so where the button
 * would be: the profile promised it, and a missing button would be a
 * mystery.
 */
export function PublishRelease({ release }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const plugins = useQuery(queries.plugins())
  const [open, setOpen] = useState(false)

  const door = vocabularyOf(config, release.work_kind).release_kinds.find(
    (one) => one.key === release.kind,
  )
  const publisher = door?.publisher ?? null
  if (publisher === null || release.status === 'released' || plugins.data === undefined) {
    return null
  }

  const plugin = plugins.data.find((one) => one.executable === publisher)
  const service = plugin?.manifest?.publish?.service ?? null
  const why =
    plugin === undefined
      ? t('publish.notInstalled', { plugin: publisher })
      : service === null
        ? t('publish.notAPublisher', { plugin: publisher })
        : !plugin.usable || !plugin.enabled
          ? t('publish.cannotRun', { plugin: publisher })
          : null

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" disabled={why !== null} onClick={() => setOpen(true)}>
        <Send aria-hidden />
        {t('publish.open', { service: service ?? publisher })}
      </Button>
      {why !== null && <span className="text-xs text-warn">{why}</span>}
      {open && service !== null && (
        <PublishDialog release={release} service={service} onClose={() => setOpen(false)} />
      )}
    </div>
  )
}

/**
 * What goes, said before it goes; then how far it has gone, and where. What
 * the release still lacks of what its door asks for is said there too, and
 * has to be let go on purpose (v0.244): the chip that says so on the card is
 * behind this dialog, and a video went out with no cover. A plugin that
 * stopped because the platform's allowance is spent, or the
 * space is not signed in, leaves the way round open: the release put out by
 * hand, in the walk the calendar opens (v0.226).
 */
function PublishDialog({
  release,
  service,
  onClose,
}: {
  release: ScheduledRelease
  service: string
  onClose: () => void
}) {
  const { t } = useTranslation()
  const day = today()
  const preview = useQuery({
    queryKey: keys.releaseStep(release.id),
    queryFn: () => releaseStep(release.id, day),
  })
  const [going, setGoing] = useState<Going | null>(null)
  const [came, setCame] = useState<Published | null>(null)
  const [halted, setHalted] = useState<string | null>(null)
  const [byHand, setByHand] = useState(false)
  const gaps = missing(release.readiness)
  const [without, setWithout] = useState(false)
  const stopped = useRef(false)

  useEffect(() => {
    let stop: (() => void) | undefined
    let gone = false
    void onPluginProgress((step) => {
      setGoing((now) =>
        now?.run === step.run
          ? { ...now, share: step.progress ?? now.share, message: step.message ?? now.message }
          : now,
      )
    }).then((unlisten) => {
      if (gone) unlisten()
      else stop = unlisten
    })
    return () => {
      gone = true
      stop?.()
    }
  }, [])

  const put = useAppMutation({
    mutationFn: async (run: string) => {
      stopped.current = false
      setGoing({ run, share: null, message: null })
      try {
        return await publishRelease(release.id, day, run)
      } finally {
        setGoing(null)
      }
    },
    refresh: [...refresh.release, keys.calendar, keys.pluginQuotas, keys.releaseStep(release.id)],
    onError: (cause) => {
      const said = stoppedBy(cause)
      if (said !== null) setHalted(said)
      else if (stopped.current) say.info(t('plugins.stopped'))
      else say.failed(cause)
    },
    onSuccess: (reply) => {
      if (reply.message != null && reply.message.trim() !== '') say.info(reply.message)
      // A link kept is said and the dialog is done; one that could not be
      // kept stays on the screen, to be copied and kept by hand.
      if (reply.refused == null && reply.recorded != null) {
        say.ok(
          reply.recorded === 'out'
            ? t('publish.out', { service })
            : t('publish.booked', { service }),
        )
        onClose()
      } else {
        setCame(reply)
      }
    },
  })

  const item = preview.data?.item ?? null
  const reason = preview.data?.reason ?? null

  if (byHand) return <StudioPack workIds={[release.work_id]} onClose={onClose} />

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && going === null) onClose()
      }}
      title={t('publish.title', { service })}
      description={t('publish.body', { service })}
      size="lg"
      dismiss={going === null ? 'cancel' : 'none'}
      footer={
        came === null &&
        halted === null && (
          <Button
            variant="primary"
            disabled={item === null || put.isPending || (gaps.length > 0 && !without)}
            disabledReason={
              item !== null && gaps.length > 0 && !without ? t('publish.lacksFirst') : undefined
            }
            onClick={() => put.mutate(crypto.randomUUID())}
          >
            <Send aria-hidden />
            {t('publish.go', { service })}
          </Button>
        )
      }
    >
      {came !== null ? (
        <Came came={came} service={service} />
      ) : halted !== null ? (
        <PublishStopped
          message={halted}
          service={service}
          count={1}
          onByHand={() => setByHand(true)}
        />
      ) : reason !== null ? (
        <p className="text-sm text-warn">
          {t('publish.notReady', { reason: t(`studio.skip.${reason}`) })}
        </p>
      ) : item === null ? null : (
        <div className="flex flex-col gap-3">
          <What item={item} coverAsked={gaps.some((gap) => gap.kind === 'cover')} />
          {gaps.length > 0 && (
            <GoingWithout
              release={release}
              checked={without}
              disabled={going !== null}
              onCheckedChange={setWithout}
            >
              {t('publish.without')}
            </GoingWithout>
          )}
          {going !== null && (
            <div className="flex items-center gap-2">
              <Progress
                size="sm"
                className="min-w-24 flex-1"
                label={t('publish.progress', { service })}
                value={going.share === null ? null : going.share * 100}
              />
              {going.message !== null && (
                <span className="max-w-64 truncate text-xs text-dim" title={going.message}>
                  {going.message}
                </span>
              )}
              <Button
                size="xs"
                variant="ghost"
                onClick={() => {
                  stopped.current = true
                  cancelPlugin(going.run).catch((cause: unknown) => say.failed(cause))
                }}
              >
                <Square aria-hidden />
                {t('plugins.stop')}
              </Button>
            </div>
          )}
        </div>
      )}
    </Dialog>
  )
}

/** What the plugin is handed: the work, the moment, the files, the words. */
function What({ item, coverAsked }: { item: StudioItem; coverAsked: boolean }) {
  const { t } = useTranslation()
  const moment = [
    item.date === null ? t('studio.noDate') : formatWeekday(item.date),
    item.time,
    item.time_zone === null
      ? null
      : `${item.time_zone}${item.offset === null ? '' : ` (${item.offset})`}`,
  ]
    .filter((part) => part !== null)
    .join(' · ')
  const said = item.fields.filter((field) => field.value.trim() !== '')

  return (
    <KeyValue>
      <KeyValueRow label={t('publish.work')}>{item.work_title}</KeyValueRow>
      <KeyValueRow label={t('publish.when')}>{moment}</KeyValueRow>
      {item.file !== null && (
        <KeyValueRow label={t('publish.file')}>
          <span className="break-all">{nameOf(item.file)}</span>
        </KeyValueRow>
      )}
      <KeyValueRow label={t('publish.cover')}>
        {item.cover === null ? (
          <span className={coverAsked ? 'text-warn' : 'text-dim'}>{t('publish.noCover')}</span>
        ) : (
          <span className="break-all">{nameOf(item.cover)}</span>
        )}
      </KeyValueRow>
      {said.map((field) => (
        <KeyValueRow key={field.key} label={sayLabel(field.label)}>
          <span className="line-clamp-3 whitespace-pre-line">{field.value}</span>
        </KeyValueRow>
      ))}
    </KeyValue>
  )
}

/** Where it went, when kilna could not keep it: the link, to keep by hand. */
function Came({ came, service }: { came: Published; service: string }) {
  const { t } = useTranslation()
  return (
    <div className="flex flex-col gap-2 text-sm">
      <p>
        {came.released == null
          ? t('publish.saidNothing', { service })
          : t('publish.wentNotKept', { service })}
      </p>
      {came.refused != null && <p className="text-warn">{sayReason(came.refused)}</p>}
      {came.released != null && (
        <Copyable
          className="self-start font-mono text-xs break-all"
          label={t('publish.copyLink')}
          copiedLabel={t('publish.linkCopied')}
        >
          {came.released.url}
        </Copyable>
      )}
    </div>
  )
}
