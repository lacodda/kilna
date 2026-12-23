import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { QueryKey } from '@tanstack/react-query'
import { useQuery } from '@tanstack/react-query'
import { ExternalLink, Square } from 'lucide-react'
import type { Take, TargetLength } from '@/lib/api/types'
import { cancelPlugin, dismissTake, keepTake } from '@/lib/api/plugins'
import { formatNumber } from '@/lib/format'
import { openExternal, shortLink } from '@/lib/link'
import { mediaKindOf, nameOf } from '@/lib/media'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh as refreshing } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { clock, type About } from '@/lib/player'
import { useAboutWork } from '@/features/work/player'
import { AudioPlayer } from '@/components/AudioPlayer'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { StatusDot } from '@/components/ui/status-dot'

/** A difference in seconds with its sign: `+4 s`, `-20 s`. */
function signed(seconds: number): string {
  const whole = Math.round(seconds)
  return `${whole > 0 ? '+' : whole < 0 ? '-' : '±'}${String(Math.abs(whole))} s`
}

/**
 * The takes a plugin offered (v0.155, FR-21 21.1), as they wait where they
 * were offered - on a work, or on a trial of an experiment's board - since
 * v0.231 (ADR 0130): a take that cost money at its service is not lost to a
 * closed dialog.
 *
 * Each take says how long it plays against the work's length, with the
 * corridor the matcher uses (v0.178), and where it is heard at the service.
 * One whose files are here plays here; one only at the service is fetched
 * when it is kept, and the button says what that spends before it is
 * pressed. A take let go comes back with Ctrl+Z.
 */
export function TakeList({
  takes,
  about,
  length,
  refresh,
}: {
  takes: readonly Take[]
  /** Whose they are: what the player says while one sounds. */
  about: About
  length: TargetLength | null
  /** What keeping or letting one go disturbs, besides the takes. */
  refresh: readonly QueryKey[]
}) {
  return (
    <ul className="flex flex-col gap-2">
      {takes.map((take) => (
        <TakeRow key={take.id} take={take} about={about} length={length} refresh={refresh} />
      ))}
    </ul>
  )
}

/** One take: what is known of it, where it is heard, a player when it
 *  sounds here, and the buttons that keep it or let it go. */
function TakeRow({
  take,
  about,
  length,
  refresh,
}: {
  take: Take
  about: About
  length: TargetLength | null
  refresh: readonly QueryKey[]
}) {
  const { t } = useTranslation()
  // The run a fetch goes as, so it can be stopped.
  const [fetching, setFetching] = useState<string | null>(null)
  const kept = take.kept_at !== null

  const keep = useAppMutation({
    mutationFn: async () => {
      const run = crypto.randomUUID()
      if (take.fetch !== null) setFetching(run)
      try {
        return await keepTake(take.id, run)
      } finally {
        setFetching(null)
      }
    },
    failure: 'takes.keepFailed',
    refresh: [...refresh, keys.pluginQuotas],
    onSuccess: (done) => {
      if (done.outside !== null) {
        say.warn(
          t('takes.kept', { label: take.label }),
          t('takes.keptOutside', { path: done.outside }),
        )
        return
      }
      say.ok(
        done.finished === null
          ? t('takes.kept', { label: take.label })
          : t('takes.keptFinished', { label: take.label, name: nameOf(done.finished) }),
      )
    },
  })
  const dismiss = useAppMutation({
    mutationFn: () => dismissTake(take.id),
    failure: 'takes.dismissFailed',
    refresh,
    onSuccess: () => say.info(t('takes.dismissed', { label: take.label })),
  })

  const sounds = take.files
    .filter((file) => mediaKindOf(file) === 'sound')
    .map((file) => ({ path: file, name: nameOf(file), where: take.label }))
  const [selected, setSelected] = useState(sounds[0]?.path ?? '')
  const fits =
    take.seconds === null || length === null
      ? null
      : Math.abs(take.seconds - length.seconds) <= length.corridor
  const said = [
    take.seconds === null ? null : clock(take.seconds),
    take.seconds === null || length === null
      ? null
      : t('takes.corridor', {
          delta: signed(take.seconds - length.seconds),
          target: clock(length.seconds),
        }),
    take.note,
    take.files.length === 0 ? null : t('takes.files', { count: take.files.length }),
  ].filter((part) => part !== null && part !== '')
  const busy = keep.isPending || dismiss.isPending

  return (
    <li
      className={cn(
        'flex flex-col gap-2 rounded-md border border-line px-3 py-2',
        kept && 'bg-softer',
      )}
      aria-label={take.label}
    >
      {/* What it is on a line of its own, the buttons under it (v0.240): beside
          them its name had 26 px of the 90 it needs. */}
      <div className="flex min-w-0 items-start gap-2">
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex min-w-0 items-baseline gap-2">
            <b className="truncate text-sm font-semibold">{take.label}</b>
            {kept && <span className="shrink-0 text-xs text-good">{t('takes.keptMark')}</span>}
          </span>
          <span className="flex min-w-0 items-center gap-1.5 text-xs text-dim">
            {fits !== null && (
              <StatusDot
                status={fits ? 'good' : 'warn'}
                label={t(fits ? 'takes.fits' : 'takes.strays')}
              />
            )}
            <span className={cn('min-w-0 tabular-nums', fits === false && 'text-warn')}>
              {said.join(' · ')}
            </span>
          </span>
        </span>
        {take.url !== null && (
          <Button
            size="icon-sm"
            variant="icon"
            title={take.url}
            aria-label={t('takes.open', { where: shortLink(take.url, 24) })}
            onClick={() => void openExternal(take.url ?? '')}
          >
            <ExternalLink aria-hidden />
          </Button>
        )}
      </div>
      {sounds.length > 0 && !kept && (
        <AudioPlayer tracks={sounds} selected={selected} onSelect={setSelected} about={about} />
      )}
      {!kept && (
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          {fetching !== null ? (
            <span className="flex items-center gap-2 text-xs text-dim">
              {t('takes.fetching')}
              <Button
                size="xs"
                variant="ghost"
                onClick={() => {
                  cancelPlugin(fetching).catch((cause: unknown) => say.failed(cause))
                }}
              >
                <Square aria-hidden />
                {t('plugins.stop')}
              </Button>
            </span>
          ) : (
            <>
              <Button size="sm" variant="soft" disabled={busy} onClick={() => keep.mutate()}>
                {take.fetch === null
                  ? t('takes.keep')
                  : take.cost === null
                    ? t('takes.fetchAndKeep')
                    : t('takes.fetchAndKeepFor', {
                        used: formatNumber(take.cost.used, 0),
                        unit: take.cost.unit,
                      })}
              </Button>
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => dismiss.mutate()}>
                {t('takes.dismiss')}
              </Button>
            </>
          )}
        </div>
      )}
    </li>
  )
}

/** What keeping or letting go a work's take disturbs: its takes, its
 *  fields and its finished file. */
function movedOn(workId: string): readonly QueryKey[] {
  return [keys.workTakes(workId), ...refreshing.work, ...refreshing.finishedFile(workId)]
}

/** The takes offered on a work, in a dialog: opened after a run that offered
 *  some, and from the work's head while any waits. */
export function TakesDialog({ workId, onClose }: { workId: string; onClose: () => void }) {
  const { t } = useTranslation()
  const offered = useQuery(queries.workTakes(workId))
  const about = useAboutWork(workId)
  const takes = offered.data?.takes ?? []
  const waiting = takes.filter((take) => take.kept_at === null).length
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('takes.title', { count: waiting })}
      size="lg"
    >
      {takes.length === 0 ? (
        <p className="text-sm text-dim">{t('takes.none')}</p>
      ) : (
        <TakeList
          takes={takes}
          about={about}
          length={offered.data?.length ?? null}
          refresh={movedOn(workId)}
        />
      )}
    </Dialog>
  )
}

/** How many takes wait on a work, for the button that opens them. */
export function useWaitingTakes(workId: string, enabled: boolean): number {
  const offered = useQuery({ ...queries.workTakes(workId), enabled })
  return (offered.data?.takes ?? []).filter((take) => take.kept_at === null).length
}
