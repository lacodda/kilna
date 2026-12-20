import { useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Send } from 'lucide-react'
import { checkPublisher, publishRelease } from '@/lib/api/publish'
import type { Published, ScheduledRelease } from '@/lib/api/types'
import { humanError, sayReason } from '@/lib/errors'
import { formatWeekday } from '@/lib/format'
import { today } from '@/lib/month'
import { stoppedBy, type Publisher } from '@/lib/publishers'
import { missing, sayNeed } from '@/lib/readiness'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say as sayLabel, useProfile, vocabularyOf } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Copyable } from '@/components/ui/copyable'
import { Progress } from '@/components/ui/progress'
import { PublishStopped } from '@/features/releases/PublishStopped'
import { StudioPack } from '@/features/releases/StudioPack'
import { usePluginRun } from '@/features/work/tabs/build/usePluginRun'

interface Props {
  publisher: Publisher
  /** The releases it takes, in the order they go out - read when it was
   *  opened: each one put out changes the calendar behind it. */
  releases: readonly ScheduledRelease[]
  onClose: () => void
}

/** Where one release of the queue stands. */
type Row =
  | { state: 'waiting' }
  | { state: 'going' }
  | { state: 'out' | 'booked'; note: string | null }
  | { state: 'unkept'; url: string | null; why: string }
  | { state: 'failed'; why: string }
  | { state: 'notSent' }
  /** It lacks something its door asks for, and was not let go without. */
  | { state: 'held' }

type Phase = 'ready' | 'going' | 'done'

/**
 * A period's releases put out through their door's plugin, one after
 * another (v0.226, FR-22 22.2): the platform's account checked once before
 * anything goes, then each release handed over as its own dialog would hand
 * it - recorded the moment it comes back, so nothing that went out is lost
 * if the window is closed partway.
 *
 * A release that lacks something its door asks for says so in its row and
 * stays behind, unless it is let go without (v0.244): the ready ones do not
 * wait for it, and it does not slip out among them.
 *
 * One release that cannot go is said in its row and the queue goes on. A
 * plugin that stops - the platform's allowance spent, the space not signed
 * in - stops the queue, and what was not sent is offered to put out by hand.
 * Stop waits for the release going to arrive: an upload cut off midway is
 * an upload to begin again.
 */
export function PublishQueue({ publisher, releases, onClose }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const { service, executable } = publisher
  const day = today()
  const { running, follow } = usePluginRun()
  const [rows, setRows] = useState<Record<string, Row>>({})
  const [phase, setPhase] = useState<Phase>('ready')
  const [halted, setHalted] = useState<string | null>(null)
  const [byHand, setByHand] = useState(false)
  const [stopping, setStopping] = useState(false)
  const [without, setWithout] = useState(false)
  const stopAsked = useRef(false)
  const lacking = releases.filter((one) => missing(one.readiness).length > 0)
  const leaving = without ? releases : releases.filter((one) => !lacking.includes(one))
  // One check per opening: what the space is signed in as may have changed
  // since the last.
  const [opened] = useState(() => crypto.randomUUID())
  const checks = publisher.offers.includes('check')

  const account = useQuery({
    queryKey: ['publish', 'queueAccount', executable, opened],
    queryFn: () => checkPublisher(executable, crypto.randomUUID()),
    enabled: checks,
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    refetchOnWindowFocus: false,
  })

  const set = (id: string, row: Row) => setRows((before) => ({ ...before, [id]: row }))
  const notSent = (rest: readonly ScheduledRelease[]) =>
    setRows((before) => {
      const after = { ...before }
      for (const one of rest) after[one.id] = { state: 'notSent' }
      return after
    })

  // The queue as one mutation: what it changed is refreshed once, when it
  // ends. A release that went is recorded by its own call all the same.
  const go = async () => {
    if (!without) for (const one of lacking) set(one.id, { state: 'held' })
    for (const [index, one] of leaving.entries()) {
      if (stopAsked.current) {
        notSent(leaving.slice(index))
        return
      }
      set(one.id, { state: 'going' })
      try {
        const reply = await follow((run) => publishRelease(one.id, day, run))
        set(one.id, rowOf(reply, t('publish.saidNothing', { service })))
      } catch (cause) {
        const said = stoppedBy(cause)
        if (said === null) {
          set(one.id, { state: 'failed', why: humanError(cause) })
          continue
        }
        setHalted(said)
        notSent(leaving.slice(index))
        return
      }
    }
  }

  const queue = useAppMutation({
    mutationFn: async () => {
      setPhase('going')
      stopAsked.current = false
      try {
        await go()
      } finally {
        setPhase('done')
      }
    },
    refresh: [...refresh.release, keys.pluginQuotas],
  })

  if (byHand) {
    const rest = releases.filter((one) => rows[one.id]?.state === 'notSent')
    return <StudioPack workIds={rest.map((one) => one.work_id)} onClose={onClose} />
  }

  const signedIn = !checks || account.data?.account != null
  // Nothing can go through the plugin now - the space is not signed in, or
  // the check itself found the day's allowance spent: all of it by hand.
  const stopped =
    account.data != null && account.data.account == null
      ? (account.data.message ?? '')
      : account.isError
        ? stoppedBy(account.error)
        : null
  const counts = tally(rows)
  const left = releases.filter((one) => rows[one.id]?.state === 'notSent').length

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && phase !== 'going') onClose()
      }}
      title={t('publish.queue.title', { service })}
      description={t('publish.queue.body', { service, count: releases.length })}
      size="lg"
      dismiss={phase === 'going' ? 'none' : phase === 'done' ? 'close' : 'cancel'}
      footer={
        phase === 'ready' ? (
          <Button
            variant="primary"
            disabled={leaving.length === 0 || !signedIn || account.isFetching}
            onClick={() => queue.mutate()}
          >
            <Send aria-hidden />
            {t('publish.queue.go', { service, count: leaving.length })}
          </Button>
        ) : phase === 'going' ? (
          <Button
            disabled={stopping}
            onClick={() => {
              stopAsked.current = true
              setStopping(true)
            }}
          >
            {t('publish.queue.stopAfter')}
          </Button>
        ) : null
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        {/* A check that stopped is said once, below, with the way round. */}
        {checks && !(account.isError && stopped !== null) && (
          <p className={account.isError ? 'text-warn' : 'text-dim'}>
            {account.isPending
              ? t('publish.queue.checking', { service })
              : account.isError
                ? humanError(account.error)
                : account.data.account == null
                  ? t('plugins.publish.signedOut', { service })
                  : t('publish.queue.account', { account: account.data.account })}
          </p>
        )}
        {checks && stopped !== null && (
          <PublishStopped
            message={stopped}
            service={service}
            count={releases.length}
            onByHand={() => {
              notSent(releases)
              setByHand(true)
            }}
          />
        )}
        {releases.length === 0 ? (
          <p>{t('publish.queue.nothing', { service })}</p>
        ) : (
          <ol className="flex max-h-[50vh] flex-col gap-1 overflow-y-auto">
            {releases.map((one) => (
              <QueueRow
                key={one.id}
                release={one}
                door={sayLabel(
                  vocabularyOf(config, one.work_kind).release_kinds.find(
                    (door) => door.key === one.kind,
                  )?.label,
                )}
                row={rows[one.id] ?? { state: 'waiting' }}
                service={service}
                share={running?.share ?? null}
                message={running?.message ?? null}
              />
            ))}
          </ol>
        )}
        {phase === 'ready' && lacking.length > 0 && (
          <Checkbox checked={without} onCheckedChange={setWithout}>
            {t('publish.queue.without', { count: lacking.length })}
          </Checkbox>
        )}
        {phase === 'done' && (
          <p>
            {t('publish.queue.done', {
              out: counts.out,
              booked: counts.booked,
              failed: counts.failed,
              left: left + counts.held,
            })}
          </p>
        )}
        {halted !== null && left > 0 && (
          <PublishStopped
            message={halted}
            service={service}
            count={left}
            onByHand={() => setByHand(true)}
          />
        )}
      </div>
    </Dialog>
  )
}

/** A row as what putting the release out came to. */
function rowOf(reply: Published, saidNothing: string): Row {
  const note = reply.message != null && reply.message.trim() !== '' ? reply.message : null
  if (reply.refused != null) {
    return { state: 'unkept', url: reply.released?.url ?? null, why: sayReason(reply.refused) }
  }
  if (reply.recorded === 'out') return { state: 'out', note }
  if (reply.recorded != null) return { state: 'booked', note }
  return { state: 'failed', why: saidNothing }
}

/** How many rows came to what. */
function tally(rows: Record<string, Row>) {
  const of = (state: Row['state']) => Object.values(rows).filter((row) => row.state === state)
  return {
    out: of('out').length,
    booked: of('booked').length,
    failed: of('failed').length + of('unkept').length,
    held: of('held').length,
  }
}

/** One release of the queue: when, what, where - and how it stands. */
function QueueRow({
  release,
  door,
  row,
  service,
  share,
  message,
}: {
  release: ScheduledRelease
  door: string
  row: Row
  service: string
  share: number | null
  message: string | null
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  // What it lacks matters until it went: after that it is the release's own
  // card that says it.
  const gaps = row.state === 'waiting' || row.state === 'held' ? missing(release.readiness) : []
  const when = [
    release.scheduled_at === null ? null : formatWeekday(release.scheduled_at),
    release.scheduled_time,
  ]
    .filter((part) => part !== null)
    .join(' · ')

  return (
    <li className="flex flex-col gap-1 rounded-md border border-line px-3 py-2">
      <div className="flex items-baseline gap-2">
        <span className="shrink-0 text-xs text-dim tabular-nums">{when}</span>
        <span className="min-w-0 flex-1 truncate font-medium" title={release.work_title}>
          {release.work_title}
        </span>
        <span className="shrink-0 text-xs text-dim">{door}</span>
        <State row={row} />
      </div>
      {gaps.length > 0 && (
        <p className="text-xs text-warn">
          {t('calendar.notReadyHint', {
            list: gaps.map((gap) => sayNeed(gap, config, release, t)).join(', '),
          })}
        </p>
      )}
      {row.state === 'going' && (
        <div className="flex items-center gap-2">
          <Progress
            size="sm"
            className="min-w-24 flex-1"
            label={t('publish.progress', { service })}
            value={share === null ? null : share * 100}
          />
          {message !== null && (
            <span className="max-w-64 truncate text-xs text-dim" title={message}>
              {message}
            </span>
          )}
        </div>
      )}
      {(row.state === 'out' || row.state === 'booked') && row.note !== null && (
        <p className="text-xs text-dim">{row.note}</p>
      )}
      {(row.state === 'failed' || row.state === 'unkept') && (
        <p className="text-xs text-warn">{row.why}</p>
      )}
      {row.state === 'unkept' && row.url !== null && (
        <Copyable
          className="self-start font-mono text-xs break-all"
          label={t('publish.copyLink')}
          copiedLabel={t('publish.linkCopied')}
        >
          {row.url}
        </Copyable>
      )}
    </li>
  )
}

/** How a row stands, in a word. */
function State({ row }: { row: Row }) {
  const { t } = useTranslation()
  const tone =
    row.state === 'out' || row.state === 'booked'
      ? 'text-good'
      : row.state === 'failed' || row.state === 'unkept'
        ? 'text-warn'
        : 'text-faint'
  return <span className={`shrink-0 text-xs ${tone}`}>{t(`publish.queue.state.${row.state}`)}</span>
}
