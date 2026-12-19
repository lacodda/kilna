import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Mark } from '@/lib/api/types'
import { formatNumber, formatYearMonth } from '@/lib/format'
import { inPeriod, monthsOf } from '@/lib/period'
import { queries } from '@/lib/query/queries'
import {
  andBlocked,
  BOOKINGS,
  tierRanges,
  clearedColumn,
  combines,
  coverDays,
  EMPTY_TICK,
  isColumnFiltered,
  logicOf,
  narrowByColumns,
  NO_VIBE,
  vibeTick,
  withLogic,
  withTicks,
  type CatalogueRow,
  type ColumnFilters,
  type ColumnId,
  type Combine,
  type Polarity,
} from '@/lib/catalogue'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { axesOf } from '@/lib/vibe'
import { allOf, say as sayLabel, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { FilterPopover } from '@/components/ui/filter-popover'
import { Input } from '@/components/ui/input'
import { CheckList } from '@/components/CheckList'
import { Scroll } from '@/components/Scroll'
import { StageChecks } from '@/components/StageChecks'
import { COLUMN_SPECS } from './columns'

interface Props {
  column: ColumnId
  filters: ColumnFilters
  onChange: (next: ColumnFilters) => void
  /** The rows the query left: what a tick counts in. */
  asked: CatalogueRow[]
  /** Shown at rest too, where no heading is hovered to find it by. */
  standing?: boolean
}

/**
 * The funnel in a column's heading: what it holds and how it is drawn, or
 * nothing for a column that answers no narrowing question.
 *
 * The words are the profile's - the same lists the query box reads. Since
 * v0.79 the status and the tier have no dropdown of their own in the toolbar:
 * a status or a tier is typed into the box (`status:draft`) or ticked here,
 * and a third way to say the same thing was one too many.
 */
export function ColumnFunnel({ column, filters, onChange, asked, standing = false }: Props) {
  const { t } = useTranslation()
  const profile = useProfile()
  const narrows = COLUMN_SPECS[column].filter
  // What the collections' and the tags' funnels offer, asked only for them.
  const collections = useQuery({ ...queries.collections(), enabled: narrows === 'collections' })
  const tags = useQuery({ ...queries.workTags(), enabled: narrows === 'tags' })
  if (narrows === undefined) return null
  const label = t(COLUMN_SPECS[column].label)

  // How the ticks are read (v0.139, FR-12 12.2): with them or without, any
  // of them or all - "all" closed where a work holds one value and two are
  // ticked, said on the control rather than left to guess.
  const logic = logicOf(filters, narrows)
  const held = filters[narrows]
  const ticks =
    typeof held === 'string' ? held.split(/\s+/).filter(Boolean).length : (held?.length ?? 0)
  const blocked = andBlocked(narrows, ticks)
  const switches = (
    <div className="flex flex-wrap items-center gap-2 pb-2">
      <SegmentedControl
        aria-label={t('catalogue.logic.polarity')}
        value={logic.polarity}
        onValueChange={(polarity) =>
          onChange(withLogic(filters, narrows, { polarity: polarity as Polarity }))
        }
      >
        <Segment value="include">{t('catalogue.logic.include')}</Segment>
        <Segment value="exclude">{t('catalogue.logic.exclude')}</Segment>
      </SegmentedControl>
      {combines(narrows) && (
        <span title={blocked ? t('catalogue.logic.andBlocked') : undefined}>
          <SegmentedControl
            aria-label={t('catalogue.logic.combine')}
            value={blocked ? 'or' : logic.combine}
            onValueChange={(combine) =>
              onChange(withLogic(filters, narrows, { combine: combine as Combine }))
            }
          >
            <Segment value="or">{t('catalogue.logic.or')}</Segment>
            <Segment value="and" disabled={blocked}>
              {t('catalogue.logic.and')}
            </Segment>
          </SegmentedControl>
        </span>
      )}
    </div>
  )

  const shell = (body: ReactNode) => (
    <FilterPopover
      title={label}
      label={t('catalogue.filterColumn', { column: label })}
      active={isColumnFiltered(filters, narrows)}
      clearLabel={t('catalogue.clear')}
      // Back to the start: no ticks, and with any of them.
      onClear={() => onChange(clearedColumn(filters, narrows))}
      // At rest the funnel is out of the way; it stays while its column is
      // narrowing, or a table narrowed by a funnel would look like a
      // smaller table.
      className={cn(
        !standing &&
          'opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100',
        'data-[active]:opacity-100 data-[popup-open]:opacity-100',
      )}
    >
      {switches}
      {body}
    </FilterPopover>
  )

  // What a tick would leave, counted in what everything but this funnel
  // leaves: read while the panel is open, not on every render.
  const others = () => narrowByColumns(asked, clearedColumn(filters, narrows))

  switch (narrows) {
    case 'title':
      return shell(
        <Input
          autoFocus
          className="text-sm"
          value={filters.title ?? ''}
          onChange={(event) => onChange({ ...filters, title: event.target.value || undefined })}
          placeholder={t('catalogue.filterTitlePlaceholder')}
          aria-label={label}
        />,
      )
    case 'statuses':
      return shell(
        <CheckList
          options={allOf(profile.config, 'statuses').map((status) => ({
            value: status.key,
            label: sayLabel(status.label),
          }))}
          chosen={filters.statuses ?? []}
          onChange={(statuses) => onChange(withTicks(filters, 'statuses', statuses))}
        />,
      )
    case 'stages':
      return shell(
        <StageChecks
          chosen={filters.stages ?? []}
          onChange={(stages) => onChange(withTicks(filters, 'stages', stages))}
        />,
      )
    case 'tiers':
      // The total's funnel since v0.140: each tier a range of the score,
      // by its letter, its word and where it starts and ends.
      return shell(
        <CheckList
          options={[
            ...tierRanges(allOf(profile.config, 'tiers')).map(({ tier, letter, from, below }) => ({
              value: tier.key,
              label: t(below === null ? 'catalogue.tierFrom' : 'catalogue.tierRange', {
                letter,
                tier: sayLabel(tier.label),
                from: formatNumber(from),
                to: below === null ? '' : formatNumber(below - 1),
              }),
            })),
            { value: EMPTY_TICK, label: t('catalogue.unscoredTick') },
          ]}
          chosen={filters.tiers ?? []}
          onChange={(tiers) => onChange(withTicks(filters, 'tiers', tiers))}
        />,
      )
    case 'booking':
      return shell(
        <CheckList
          options={BOOKINGS.map((one) => ({ value: one, label: t(`catalogue.booking.${one}`) }))}
          chosen={filters.booking ?? []}
          onChange={(booking) => onChange(withTicks(filters, 'booking', booking))}
        />,
      )
    case 'out':
      return shell(
        <PeriodTicks
          rows={others}
          daysOf={(row) => row.out ?? []}
          empty={t('catalogue.notOut')}
          chosen={filters.out ?? []}
          onChange={(out) => onChange(withTicks(filters, 'out', out))}
        />,
      )
    case 'covers':
      return shell(
        <PeriodTicks
          rows={others}
          daysOf={coverDays}
          empty={t('catalogue.noCover')}
          chosen={filters.covers ?? []}
          onChange={(covers) => onChange(withTicks(filters, 'covers', covers))}
        />,
      )
    case 'collections':
      return shell(
        <CheckList
          options={[
            { value: EMPTY_TICK, label: t('catalogue.logic.empty') },
            ...(collections.data ?? []).map((one) => ({ value: one.id, label: one.title })),
          ]}
          chosen={filters.collections ?? []}
          onChange={(next) => onChange(withTicks(filters, 'collections', next))}
        />,
      )
    case 'tags':
      return shell(
        <CheckList
          options={[
            { value: EMPTY_TICK, label: t('catalogue.logic.empty') },
            ...(tags.data ?? []).map(([tag]) => ({ value: tag, label: tag })),
          ]}
          chosen={filters.tags ?? []}
          onChange={(next) => onChange(withTicks(filters, 'tags', next))}
        />,
      )
    case 'vibe': {
      // The three lines, each with its words, and the works nobody has
      // said anything of (FR-02). A profile with no lines has no funnel.
      const axes = axesOf(profile.config)
      if (axes === undefined) return null
      const lines = [
        ['mood', axes.moods],
        ['character', axes.characters],
        ['complexity', axes.complexities],
      ] as const
      return shell(
        <CheckList
          options={[
            { value: NO_VIBE, label: t('vibe.unsaid') },
            ...lines.flatMap(([line, words]) =>
              words.map((word) => ({
                value: vibeTick(line, word.key),
                label: sayLabel(word.label),
              })),
            ),
          ]}
          chosen={filters.vibe ?? []}
          onChange={(vibe) => onChange(withTicks(filters, 'vibe', vibe))}
        />,
      )
    }
    case 'marks': {
      // A profile that defines no marks has nothing to tick, and a funnel
      // opening on an empty panel would be a control that does nothing.
      const marks = profile.config.marks ?? []
      if (marks.length === 0) return null
      return shell(
        <MarkTicks
          marks={marks}
          rows={others}
          chosen={filters.marks ?? []}
          onChange={(next) => onChange(withTicks(filters, 'marks', next))}
        />,
      )
    }
  }
}

/**
 * The marks to tick, each with how many of the works on show carry it, of how
 * many (v0.235): "Cover to redraw · 26 of 38" is how much of the job is left
 * and how much is done.
 */
function MarkTicks({
  marks,
  rows,
  chosen,
  onChange,
}: {
  marks: readonly Mark[]
  rows: () => CatalogueRow[]
  chosen: string[]
  onChange: (next: string[]) => void
}) {
  const { t } = useTranslation()
  const counted = rows()
  const option = (value: string, label: string, carries: (row: CatalogueRow) => boolean) => ({
    value,
    label: t('catalogue.tickOf', {
      label,
      count: counted.filter(carries).length,
      total: counted.length,
    }),
  })
  return (
    <CheckList
      options={[
        option(EMPTY_TICK, t('catalogue.logic.empty'), (row) => row.marks.length === 0),
        ...marks.map((mark) =>
          option(mark.key, sayLabel(mark.label), (row) => row.marks.includes(mark.key)),
        ),
      ]}
      chosen={chosen}
      onChange={onChange}
    />
  )
}

/**
 * The months some days of the works fall in, the newest first, each with how
 * many works do (v0.235) - and the years over them once there are more months
 * than a year has.
 */
function PeriodTicks({
  rows,
  daysOf,
  empty,
  chosen,
  onChange,
}: {
  rows: () => CatalogueRow[]
  daysOf: (row: CatalogueRow) => readonly string[]
  /** The word for a work with no such day. */
  empty: string
  chosen: string[]
  onChange: (next: string[]) => void
}) {
  const { t } = useTranslation()
  const lists = rows().map(daysOf)
  const months = monthsOf(lists)
  const inYear = (year: string) =>
    lists.filter((days) => days.some((day) => inPeriod(day, year))).length
  const option = (value: string, label: string, count: number) => ({
    value,
    label: t('catalogue.tickCount', { label, count }),
  })
  const options = months.flatMap(([month, count], at) => {
    const year = month.slice(0, 4)
    const opens = months.length > 12 && months[at - 1]?.[0].slice(0, 4) !== year
    return [
      ...(opens ? [option(year, year, inYear(year))] : []),
      option(month, formatYearMonth(month), count),
    ]
  })
  // A period ticked and emptied since by another filter is still there to be
  // unticked.
  const gone = chosen.filter(
    (period) => period !== EMPTY_TICK && !options.some((one) => one.value === period),
  )
  return (
    <Scroll fit label={t('catalogue.months')} className="max-h-72" contentClassName="flex flex-col">
      <CheckList
        options={[
          option(EMPTY_TICK, empty, lists.filter((days) => days.length === 0).length),
          ...gone.map((period) => option(period, formatYearMonth(period), 0)),
          ...options,
        ]}
        chosen={chosen}
        onChange={onChange}
      />
    </Scroll>
  )
}
