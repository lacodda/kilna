import { useEffect } from 'react'
import { useNavigate, useParams, useSearchParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Calibration, ScoredWork, WorkKind } from '@/lib/api/types'
import { formatDay, formatDelta, formatTotal } from '@/lib/format'
import { addDays, daysInMonth, monthOf, today } from '@/lib/month'
import { queries } from '@/lib/query/queries'
import { useEntryState } from '@/lib/trail'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame, Pane } from '@/components/ui/frame'
import { Loaded } from '@/components/Loaded'
import { Drift } from '@/features/calibration/Drift'
import { JudgedText, ScoreAgain, type Asked } from '@/features/calibration/ScoreAgain'

/** A work asked for, and its two totals once it has been scored again. */
interface Item extends Asked {
  wasAndIs: readonly [number, number] | null
}

/** What a work named in the address stood at when the screen was opened on it. */
type Stood = Record<string, { total: number; at: string }>

/**
 * Old works scored again with the old marks out of sight (v1.39, ADR 0206): the
 * five a month asks for, or the ones named in the address - whose place and
 * score are far apart - and beside them how far the marks have moved.
 */
export function CalibrationView() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const profile = useProfile()
  const kinds = profile.config.work_kinds.filter((one) => (one.axes?.length ?? 0) > 0)
  const { kind: asked } = useParams<{ kind: string }>()
  const [search] = useSearchParams()
  const kind = kinds.find((one) => one.key === asked) ?? kinds[0]
  const named = search.get('works')?.split(',').filter(Boolean)

  if (kind === undefined) {
    return (
      <Frame>
        <EmptyState title={t('calibration.nothing')} body={t('score.noAxes')} className="flex-1" />
      </Frame>
    )
  }
  return (
    <Frame
      head={
        <>
          <h1 className="text-base font-semibold">{t('nav.calibration')}</h1>
          {kinds.length > 1 && (
            <ChipGroup
              required
              aria-label={t('works.kind')}
              value={[kind.key]}
              onValueChange={(next) => {
                if (next[0] !== undefined)
                  void navigate(`/calibration/${next[0]}`, { replace: true })
              }}
            >
              {kinds.map((one) => (
                <Chip key={one.key} value={one.key}>
                  {sayLabel(one.label)}
                </Chip>
              ))}
            </ChipGroup>
          )}
        </>
      }
    >
      <Read key={kind.key} kind={kind} named={named} />
    </Frame>
  )
}

function Read({ kind, named }: { kind: WorkKind; named: string[] | undefined }) {
  const calibration = useQuery(queries.calibration(kind.key, today()))
  const rows = useQuery({ ...queries.catalogue(), enabled: named !== undefined })
  return (
    <Loaded query={calibration} fill>
      {(read) =>
        named === undefined ? (
          <Bench
            kind={kind}
            read={read}
            items={read.works.map((work) => ({
              workId: work.work_id,
              title: work.title,
              versionId: work.version_id,
              scoredAt: work.scored_at,
              wasAndIs: work.was_and_is ?? null,
            }))}
          />
        ) : (
          <Loaded query={rows} fill>
            {(works) => <Named kind={kind} read={read} named={named} works={works} />}
          </Loaded>
        )
      }
    </Loaded>
  )
}

/** The works named in the address: scored again is scored since it was opened. */
function Named({
  kind,
  read,
  named,
  works,
}: {
  kind: WorkKind
  read: Calibration
  named: string[]
  works: ScoredWork[]
}) {
  const found = named.flatMap((id) => works.find((one) => one.work_id === id) ?? [])
  const [stood, setStood] = useEntryState<Stood>('calibration.stood', () =>
    Object.fromEntries(
      found.flatMap((one) =>
        one.total === null || one.scored_at === null
          ? []
          : [[one.work_id, { total: one.total, at: one.scored_at }]],
      ),
    ),
  )
  // Kept as it was read: coming back, a work scored meanwhile would otherwise
  // stand at its new score and be asked for once more.
  useEffect(() => setStood((read) => read), [setStood])
  return (
    <Bench
      kind={kind}
      read={read}
      named
      items={found.map((one) => {
        const was = stood[one.work_id]
        return {
          workId: one.work_id,
          title: one.title,
          scoredAt: was?.at ?? null,
          wasAndIs:
            was === undefined || one.total === null || one.scored_at === was.at
              ? null
              : [was.total, one.total],
        }
      })}
    />
  )
}

/** The work being scored on the left; on the right what it comes to, or its
 *  text while it is being read. */
function Bench({
  kind,
  read,
  items,
  named = false,
}: {
  kind: WorkKind
  read: Calibration
  items: Item[]
  named?: boolean
}) {
  const { t } = useTranslation()
  // Put off for now: asked again once the others are done.
  const [later, setLater] = useEntryState<string[]>('calibration.later', [])
  const [reading, setReading] = useEntryState('calibration.reading', false)
  const waiting = items.filter((item) => item.wasAndIs === null)
  const done = items.filter((item) => item.wasAndIs !== null)
  const turn = (item: Item) => later.lastIndexOf(item.workId)
  const [next] = [...waiting].sort((a, b) => turn(a) - turn(b))

  return (
    <div className="flex min-h-0 flex-1 gap-2.5">
      {next === undefined ? (
        <Pane label={t('nav.calibration')} className="max-w-100" bodyClassName="p-4">
          <EmptyState
            plain
            title={items.length === 0 ? t('calibration.nothing') : t('calibration.done')}
            body={
              named
                ? undefined
                : items.length === 0
                  ? t('calibration.nothingBody')
                  : t('calibration.doneBody', { day: formatDay(nextMonth(today())) })
            }
          />
        </Pane>
      ) : (
        <ScoreAgain
          key={next.workId}
          item={next}
          kind={kind}
          at={done.length + 1}
          of={items.length}
          reading={reading}
          onReading={setReading}
          onLater={waiting.length > 1 ? () => setLater((put) => [...put, next.workId]) : undefined}
        />
      )}
      {reading && next !== undefined ? (
        // A key of its own: the scales beside it stand under the work's.
        <JudgedText key={`text:${next.workId}`} item={next} kind={kind} />
      ) : (
        <Pane label={t('calibration.moved')} bodyClassName="flex flex-col gap-5 p-4">
          {done.length > 0 && (
            <section className="flex flex-col gap-1">
              <h2 className="text-sm font-semibold">{t('calibration.scoredAgain')}</h2>
              <ul>
                {done.map((item) => (
                  <Again key={item.workId} item={item} />
                ))}
              </ul>
            </section>
          )}
          <Drift kind={kind} read={read} />
        </Pane>
      )}
    </div>
  )
}

/** The two totals of a work: the old one is told once the new one is given. */
function Again({ item }: { item: Item }) {
  if (item.wasAndIs === null) return null
  const [was, is] = item.wasAndIs
  return (
    <li className="flex items-center gap-2.5 border-b border-line py-1.5 text-sm">
      <span className="min-w-0 flex-1 truncate font-medium" title={item.title}>
        {item.title}
      </span>
      <span className="font-mono text-dim">{formatTotal(was)}</span>
      <span aria-hidden className="text-faint">
        →
      </span>
      <span className="font-mono">{formatTotal(is)}</span>
      <span
        className={cn(
          'w-12 text-right font-mono text-xs',
          Math.abs(is - was) >= 3 ? 'text-warn' : 'text-dim',
        )}
      >
        {formatDelta(is - was, 1)}
      </span>
    </li>
  )
}

/** The first day of the month after the one `day` is in. */
function nextMonth(day: string): string {
  return addDays(`${day.slice(0, 7)}-01`, daysInMonth(monthOf(day)))
}
