import { useTranslation } from 'react-i18next'
import {
  AudioLines,
  Check,
  CornerDownRight,
  Dot,
  Flag,
  Pencil,
  TriangleAlert,
  X,
} from 'lucide-react'
import type { TrialCard } from '@/lib/api/types'
import { opening, type SeriesRows } from '@/lib/trials'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { RowButton } from '@/components/ui/list-row'
import { ReorderGrip, ReorderIndicator, useReorder } from '@/components/ui/reorderable-list'
import { Skeleton } from '@/components/ui/skeleton'

interface Props {
  series: SeriesRows[]
  selected: string | null
  onSelect: (id: string) => void
  /** A row let go at index `to` of the rows its series shows. */
  onMove: (group: SeriesRows, id: string, to: number) => void
  onRename: (series: string) => void
  /** A move or a name is being saved. */
  busy: boolean
  /** Trials that arrived while the board was watched. */
  fresh: ReadonlySet<string>
  /** Rows to draw while a sweep is being written, at the foot of the list. */
  coming: number
}

/**
 * The trials of a board as the list beside the open one draws them (v0.95):
 * series by series, each a tree - a variation indented under the trial it
 * varies - and every row saying at a glance what it is: its verdict, what it
 * moves, an anchor lost, the takes it was heard by, whether it went anywhere.
 */
export function TrialList({
  series,
  selected,
  onSelect,
  onMove,
  onRename,
  busy,
  fresh,
  coming,
}: Props) {
  return (
    <div className="flex flex-col gap-3 p-1.5">
      {series.map((group) => (
        <Series
          key={group.series}
          group={group}
          selected={selected}
          onSelect={onSelect}
          onMove={(id, to) => onMove(group, id, to)}
          onRename={() => onRename(group.series)}
          busy={busy}
          fresh={fresh}
        />
      ))}
      {Array.from({ length: coming }, (_, index) => (
        <Skeleton key={index} className="mx-2.5 h-8" />
      ))}
    </div>
  )
}

/**
 * One series: its name, renamed where it stands, and its trials, put in order
 * by the grip of a row or with Alt and an arrow on it (v0.243).
 */
function Series({
  group,
  selected,
  onSelect,
  onMove,
  onRename,
  busy,
  fresh,
}: {
  group: SeriesRows
  selected: string | null
  onSelect: (id: string) => void
  onMove: (id: string, to: number) => void
  onRename: () => void
  busy: boolean
  fresh: ReadonlySet<string>
}) {
  const { t } = useTranslation()
  const name = group.series || t('trials.noSeries')
  const order = useReorder({
    order: group.rows.map((row) => row.card.trial.id),
    onMove,
    disabled: busy,
  })
  return (
    <section aria-label={name}>
      <div className="group/series flex min-h-6 items-center gap-1 px-2.5 pb-1">
        <h2 className="caption min-w-0 truncate">{name}</h2>
        <Button
          size="icon-xs"
          variant="icon"
          className="shrink-0 opacity-0 group-hover/series:opacity-100 focus-visible:opacity-100"
          aria-label={t('trials.renameSeriesOf', { series: name })}
          title={t('trials.renameSeries')}
          onClick={onRename}
        >
          <Pencil aria-hidden />
        </Button>
      </div>
      <div {...order.listProps} className="relative">
        <ul className="flex flex-col">
          {group.rows.map(({ card, depth }) => (
            <li
              key={card.trial.id}
              {...order.rowProps(card.trial.id)}
              className={cn(
                'group/row flex items-center',
                order.dragging === card.trial.id && 'opacity-50',
              )}
              style={{ paddingLeft: `${String(Math.min(depth, 6) * 14)}px` }}
            >
              {/* Nothing to put in order where there is one. */}
              {group.rows.length > 1 && (
                <ReorderGrip
                  {...order.gripProps(card.trial.id)}
                  title={t('trials.moveHint')}
                  className="opacity-0 group-hover/row:opacity-100"
                />
              )}
              <TrialRow
                card={card}
                child={depth > 0}
                selected={card.trial.id === selected}
                fresh={fresh.has(card.trial.id)}
                onSelect={() => onSelect(card.trial.id)}
              />
            </li>
          ))}
        </ul>
        <ReorderIndicator offset={order.slotOffset} />
      </div>
    </section>
  )
}

function TrialRow({
  card,
  child,
  selected,
  fresh,
  onSelect,
}: {
  card: TrialCard
  child: boolean
  selected: boolean
  fresh: boolean
  onSelect: () => void
}) {
  const { t } = useTranslation()
  const { trial } = card
  const words = trial.angle.trim() || opening(trial.body) || t('trials.empty')
  const verdict =
    trial.verdict === 'keep' ? (
      <Check aria-label={t('trials.verdict.keep')} className="text-good" />
    ) : trial.verdict === 'drop' ? (
      <X aria-label={t('trials.verdict.drop')} />
    ) : (
      <Dot aria-label={t('trials.verdict.open')} />
    )
  return (
    <RowButton
      selected={selected}
      onClick={onSelect}
      className={cn(trial.verdict === 'drop' && 'set-aside')}
      start={
        <span className="flex items-center gap-0.5">
          {child && <CornerDownRight aria-hidden className="size-3 text-faint" />}
          {verdict}
        </span>
      }
      description={trial.angle.trim() === '' ? undefined : opening(trial.body)}
      end={
        <>
          {fresh && (
            <span className="rounded-sm bg-accent-soft px-1 text-2xs text-accent">
              {t('trials.fresh')}
            </span>
          )}
          {trial.run_first && (
            <Flag aria-label={t('trials.runFirst')} className="size-3.5 text-accent" />
          )}
          {card.lost_anchors.length > 0 && (
            <TriangleAlert
              aria-label={t('trials.lostAnchors', { anchors: card.lost_anchors.join(', ') })}
              className="size-3.5 text-warn"
            />
          )}
          {card.takes.length > 0 && (
            <span
              className="flex items-center gap-0.5"
              title={t('trials.takes', { count: card.takes.length })}
            >
              <AudioLines aria-hidden className="size-3.5" />
              {card.takes.length}
            </span>
          )}
          {card.harvest.length > 0 && (
            <span
              className="text-good"
              title={t('trials.harvested', { count: card.harvest.length })}
            >
              →{card.harvest.length}
            </span>
          )}
        </>
      }
    >
      {words}
    </RowButton>
  )
}
