import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Eye, EyeOff } from 'lucide-react'
import type { Axis, WorkKind } from '@/lib/api/types'
import { scoreWork } from '@/lib/api/scores'
import { clearScoreDraft, readScoreDraft, SCORE_AGAIN, writeScoreDraft } from '@/lib/drafts'
import { formatDay } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { defaultJudged, judgedVersions, rubricFor } from '@/lib/scoring'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Pane } from '@/components/ui/frame'
import { AxisBar } from '@/components/ui/tier'
import { Loaded } from '@/components/Loaded'
import { textMetrics } from '@/features/work/tabs/versions/metrics'
import { ReadingText } from '@/features/work/tabs/versions/ReadingText'

/** A work asked to be scored again. */
export interface Asked {
  workId: string
  title: string
  /** The text it is to be scored by; the current one when it is not said. */
  versionId?: string
  scoredAt: string | null
}

/** The version a work is scored by again: the one said, or its current draft. */
function useJudged(item: Asked, kind: WorkKind): string | undefined {
  const versions = useQuery({
    ...queries.versions(item.workId),
    enabled: item.versionId === undefined,
  })
  return (
    item.versionId ??
    defaultJudged(judgedVersions(versions.data ?? [], kind.version_roles ?? []))?.id
  )
}

/**
 * A work scored again (v1.39): its axes on empty scales, and not a word of the
 * marks it has. What is marked is kept until it is recorded, as a score half
 * given on its card is.
 */
export function ScoreAgain({
  item,
  kind,
  at,
  of,
  reading,
  onReading,
  onLater,
}: {
  item: Asked
  kind: WorkKind
  at: number
  of: number
  /** Its text stands beside the scales. */
  reading: boolean
  onReading: (reading: boolean) => void
  /** Put it off; absent for the last one. */
  onLater?: () => void
}) {
  const { t } = useTranslation()
  const axes = kind.axes ?? []
  const versionId = useJudged(item, kind)
  const [values, setValues] = useState<Record<string, number>>(
    () => readScoreDraft(item.workId, SCORE_AGAIN)?.axes ?? {},
  )
  const [done, setDone] = useState(false)
  const left = axes.filter((axis) => values[axis.key] === undefined).length

  useEffect(() => {
    if (!done) writeScoreDraft(item.workId, { axes: values, note: '', version: '' }, SCORE_AGAIN)
  }, [item.workId, values, done])

  const save = useAppMutation({
    mutationFn: () => scoreWork(item.workId, { axes: values, version_id: versionId }),
    failure: 'toast.scoreSaveFailed',
    refresh: refresh.score(item.workId),
    onSuccess: () => {
      setDone(true)
      clearScoreDraft(item.workId, SCORE_AGAIN)
    },
  })

  return (
    <Pane
      label={t('nav.calibration')}
      className="max-w-100"
      bodyClassName="flex flex-col gap-4 p-4"
      head={
        <>
          <h2 className="min-w-0 flex-1 truncate text-sm font-semibold" title={item.title}>
            {item.title}
          </h2>
          <span className="font-mono text-xs text-dim">{t('calibration.at', { at, of })}</span>
          {onLater !== undefined && (
            <Button variant="ghost" size="sm" disabled={save.isPending} onClick={onLater}>
              {t('calibration.later')}
            </Button>
          )}
        </>
      }
      foot={
        <>
          <Button size="sm" aria-pressed={reading} onClick={() => onReading(!reading)}>
            {reading ? <EyeOff aria-hidden /> : <Eye aria-hidden />}
            {t(reading ? 'calibration.hideText' : 'calibration.showText')}
          </Button>
          <span className="ml-auto text-xs text-dim">
            {left > 0 && left < axes.length && t('calibration.left', { count: left })}
          </span>
          <Button
            variant="primary"
            size="sm"
            // Half the axes make a total that says nothing beside a whole one.
            disabled={left > 0 || save.isPending || done}
            onClick={() => save.mutate()}
          >
            {t(at < of ? 'calibration.saveNext' : 'score.save')}
          </Button>
        </>
      }
    >
      <p className="text-xs text-dim">
        {item.scoredAt === null
          ? t('calibration.about')
          : t('calibration.aboutDay', { day: formatDay(item.scoredAt) })}
      </p>
      {axes.map((axis) => (
        <Scale
          key={axis.key}
          axis={axis}
          value={values[axis.key]}
          onChange={(mark) =>
            setValues((current) => {
              const next = { ...current }
              if (mark === undefined) delete next[axis.key]
              else next[axis.key] = mark
              return next
            })
          }
        />
      ))}
    </Pane>
  )
}

/** One axis, its name over its scale: the column is too narrow for a row. */
function Scale({
  axis,
  value,
  onChange,
}: {
  axis: Axis
  value: number | undefined
  onChange: (mark: number | undefined) => void
}) {
  const { t } = useTranslation()
  const [hovered, setHovered] = useState<number | undefined>(undefined)
  const weighed = hovered ?? value
  const rubric = weighed === undefined ? undefined : rubricFor(axis, weighed)
  const label = sayLabel(axis.label)
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-baseline gap-2 text-xs">
        <span className="font-semibold">{label}</span>
        <span className="ml-auto font-mono tabular-nums">{value ?? '—'}</span>
      </div>
      <AxisBar
        scale={axis.scale}
        value={value}
        label={label}
        valueText={value === undefined ? t('score.unjudged') : String(value)}
        onPreview={setHovered}
        onChange={onChange}
      />
      {/* Its room is kept, so the scales under it stay where they are. */}
      <span className="h-4 truncate text-xs text-dim">
        {rubric === undefined
          ? sayLabel(axis.description)
          : `${rubric.at} - ${sayLabel(rubric.label)}`}
      </span>
    </div>
  )
}

/** The text a work is scored by again. */
export function JudgedText({ item, kind }: { item: Asked; kind: WorkKind }) {
  const { t } = useTranslation()
  const versionId = useJudged(item, kind)
  const version = useQuery({
    ...queries.version(versionId ?? ''),
    enabled: versionId !== undefined,
  })
  const role = kind.version_roles?.find((one) => one.key === version.data?.role)
  const markdown = role?.body === 'markdown'
  return (
    <Pane
      label={item.title}
      head={
        <span className="text-xs text-dim">
          {role === undefined ? '' : `${sayLabel(role.label)} · v${version.data?.revision ?? ''}`}
        </span>
      }
    >
      <Loaded query={version} plain isEmpty={(found) => found === null}>
        {(found) => (
          <ReadingText
            body={found?.body ?? ''}
            markdown={markdown}
            added={[]}
            metrics={textMetrics(markdown, role?.sung === true)}
          />
        )}
      </Loaded>
      {versionId === undefined && <p className="p-4 text-sm text-dim">{t('calibration.noText')}</p>}
    </Pane>
  )
}
