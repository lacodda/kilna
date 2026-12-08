import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { PluginCandidate, TargetLength } from '@/lib/api/types'
import { keepPluginCandidate } from '@/lib/api/plugins'
import { formatNumber } from '@/lib/format'
import { mediaKindOf, nameOf } from '@/lib/media'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { AudioPlayer, clock } from '@/components/AudioPlayer'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { StatusDot } from '@/components/ui/status-dot'

interface Props {
  workId: string
  candidates: readonly PluginCandidate[]
  /** How long the work is meant to run and the corridor a take fits
   *  within, as the backend read them from the work (v0.178); null when
   *  the work says no length. */
  length: TargetLength | null
  onClose: () => void
}

/**
 * The results a plugin offered to choose from (v0.155, FR-21 21.1): the takes
 * a generator made, each with how long it plays and how far it strays from
 * what was asked. Nothing is kept until one is picked; the pick is kept as a
 * run's answer is - its fields merged, its files the work's.
 *
 * A take is heard before it is chosen (v0.178): a player beside each, on
 * the files where the generator left them, one playing at a time. Its length
 * is held against the work's with the corridor the matcher uses - inside
 * it, a green mark; outside, a warning - read by the backend once, so the
 * window parses no length and keeps no corridor of its own.
 */
export function PluginCandidates({ workId, candidates, length, onClose }: Props) {
  const { t } = useTranslation()
  const keep = useAppMutation({
    mutationFn: (candidate: PluginCandidate) => keepPluginCandidate(workId, candidate),
    failure: 'plugins.candidateFailed',
    refresh: refresh.work,
    onSuccess: () => {
      say.ok(t('plugins.candidateKept'))
      onClose()
    },
  })
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('plugins.candidatesTitle', { count: candidates.length })}
      size="lg"
    >
      {/* One take at a time: starting one pauses whichever was playing, so
          two takes are never heard over each other. */}
      <ul
        className="flex flex-col gap-3"
        onPlayCapture={(event) => {
          const list = event.currentTarget
          for (const audio of list.querySelectorAll('audio')) {
            if (audio !== event.target) audio.pause()
          }
        }}
      >
        {candidates.map((candidate, index) => (
          <Take
            key={`${candidate.label}:${String(index)}`}
            candidate={candidate}
            length={length}
            keeping={keep.isPending}
            onKeep={() => keep.mutate(candidate)}
          />
        ))}
      </ul>
    </Dialog>
  )
}

/** One take: its name and what is known of it, a player when it sounds, and
 *  the button that keeps it. */
function Take({
  candidate,
  length,
  keeping,
  onKeep,
}: {
  candidate: PluginCandidate
  length: TargetLength | null
  keeping: boolean
  onKeep: () => void
}) {
  const { t } = useTranslation()
  const sounds = candidate.files
    .filter((file) => mediaKindOf(file) === 'sound')
    .map((file) => ({ path: file, name: nameOf(file), where: candidate.label }))
  const [selected, setSelected] = useState(sounds[0]?.path ?? '')
  const fits =
    candidate.seconds === null || length === null
      ? null
      : Math.abs(candidate.seconds - length.seconds) <= length.corridor

  return (
    <li className="flex flex-col gap-2 rounded-md border border-line px-3 py-2">
      <div className="flex items-center gap-3">
        <span className="flex min-w-0 flex-1 flex-col">
          <b className="truncate text-sm font-semibold">{candidate.label}</b>
          <span className="flex min-w-0 items-center gap-1.5 text-xs text-dim">
            {fits !== null && (
              <StatusDot
                status={fits ? 'good' : 'warn'}
                label={t(fits ? 'plugins.candidateFits' : 'plugins.candidateStrays')}
              />
            )}
            <span className={cn('truncate', fits === false && 'text-warn')}>
              {[
                candidate.seconds === null
                  ? null
                  : t('plugins.candidateSeconds', {
                      seconds: formatNumber(candidate.seconds, 0),
                    }),
                candidate.seconds === null || length === null
                  ? null
                  : t('plugins.candidateCorridor', {
                      delta: signed(candidate.seconds - length.seconds),
                      target: clock(length.seconds),
                    }),
                candidate.note,
                candidate.files.length === 0
                  ? null
                  : t('plugins.candidateFiles', { count: candidate.files.length }),
              ]
                .filter((part) => part !== null && part !== '')
                .join(' · ')}
            </span>
          </span>
        </span>
        <Button size="sm" variant="soft" disabled={keeping} onClick={onKeep}>
          {t('plugins.candidateKeep')}
        </Button>
      </div>
      {sounds.length > 0 && (
        <AudioPlayer tracks={sounds} selected={selected} onSelect={setSelected} request={0} />
      )}
    </li>
  )
}

/** A difference in seconds with its sign: `+4 s`, `-20 s`. */
function signed(seconds: number): string {
  const whole = Math.round(seconds)
  return `${whole > 0 ? '+' : whole < 0 ? '-' : '±'}${String(Math.abs(whole))} s`
}
