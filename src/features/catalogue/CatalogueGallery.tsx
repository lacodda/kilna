import type { ComponentProps, PointerEvent, ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { fileSrc, thumbSrc } from '@/lib/api/assets'
import {
  ALL_COLUMNS,
  isColumnFiltered,
  type CatalogueRow,
  type ColumnFilters,
  type ColumnId,
  type Sort,
  type SortColumn,
} from '@/lib/catalogue'
import { coverStyle } from '@/lib/cover'
import { formatDay } from '@/lib/format'
import { mediaKindOf } from '@/lib/media'
import { queries } from '@/lib/query/queries'
import { useKeptScroll } from '@/lib/trail'
import { labelOf, useProfile, vocabularyOf } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { EmptyState } from '@/components/ui/empty-state'
import { Panel } from '@/components/ui/panel'
import { ScrollArea } from '@/components/ui/scroll-area'
import { TableSortButton } from '@/components/ui/table'
import { Tile, TileAction, TileButton } from '@/components/ui/tile-button'
import { RowContextMenu, RowMenu } from '@/components/RowMenu'
import { RowTick } from '@/components/RowTick'
import { WorkRepeatMark } from '@/components/RepeatMark'
import { MarksCell } from './CatalogueCell'
import { ColumnFunnel } from './ColumnFunnel'
import { COLUMN_SPECS } from './columns'
import { GroupBand } from './GroupBand'
import { RowStar } from '@/components/RowStar'
import { GROUPLESS, useCatalogueList, type CatalogueListProps } from './useCatalogueList'

interface Props extends CatalogueListProps {
  sort: Sort
  onReorder: (column: SortColumn) => void
  columnFilters: ColumnFilters
  onColumnFilters: (next: ColumnFilters) => void
  /** What the query left, for the funnels to count in. */
  asked: CatalogueRow[]
  kindNarrowed: boolean
}

/** What covers are gone over by, whatever columns the table draws: one line of
 * them, where the table's dozen took two. */
const OFFERED: readonly ColumnId[] = ['title', 'status', 'marks', 'total', 'out', 'cover']

/**
 * The catalogue as covers (v0.235): the same works the table would show - the
 * same narrowing, order, groups and ticks - each by its picture, with its
 * marks and the day its cover last changed under it.
 *
 * Going over the covers of forty works was forty cards opened one by one: in
 * the table a cover is a chip of twenty pixels, and which of them were done
 * already was nowhere to be seen. A press on the picture opens the work at
 * its cover, and from there the next one is an arrow away; a press on the
 * title opens it where its kind was left, as a row does.
 *
 * The line over the tiles is the table's headings without the table: what it
 * can be ordered by, and the funnels - and any other heading the list is
 * ordered or narrowed by at the moment, which has to be in sight to be undone.
 */
export function CatalogueGallery(props: Props) {
  const { t } = useTranslation()
  const {
    surface,
    dropOn,
    twinDialog,
    blocks,
    folds,
    rooms,
    sentinel,
    groupLabel,
    actionsFor,
    ticks,
  } = useCatalogueList(props)
  const { rows, selected } = props
  const covers = new Map(useQuery(queries.covers()).data)
  const keptScroll = useKeptScroll('gallery')

  return (
    <div ref={surface} data-list="catalogue" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <Panel className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden ring-in">
        <GalleryHead {...props}>
          <Checkbox
            checked={ticks.all}
            indeterminate={ticks.chosen.length > 0 && !ticks.all}
            onCheckedChange={ticks.toggleAll}
            aria-label={t('catalogue.selectAll')}
          />
        </GalleryHead>
        <ScrollArea label={t('nav.catalogue')} className="flex-1" viewportRef={keptScroll}>
          {rows.length === 0 && (
            <EmptyState
              variant="filtered"
              title={t('empty.worksFiltered')}
              body={t('empty.worksFilteredBody')}
              action={<Button onClick={props.onClearFilters}>{t('empty.clearFilters')}</Button>}
            />
          )}
          {rows.length > 0 &&
            blocks.map((block, index) => {
              const key = block.key ?? GROUPLESS
              const folded = folds(block.key)
              const landing =
                props.drop !== null && props.groupBy === 'collection' && block.key !== null
                  ? block.key
                  : null
              return (
                <section key={key} aria-label={groupLabel(block.key)}>
                  {props.groupBy !== 'none' && (
                    <div
                      className={cn(
                        'border-b border-line bg-softer px-1',
                        landing !== null &&
                          props.drop?.over === landing &&
                          'bg-accent-soft forced-selected',
                      )}
                      {...(landing === null
                        ? {}
                        : { 'data-collection-drop': landing, ...props.drop?.target(landing) })}
                    >
                      <GroupBand
                        label={groupLabel(block.key)}
                        count={block.rows.length}
                        folded={folded}
                        onToggle={() => props.onToggleGroup(key)}
                      />
                    </div>
                  )}
                  {!folded && (
                    <ul className="grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-x-3 gap-y-4 p-3">
                      {block.rows.slice(0, rooms[index] ?? 0).map((row) => (
                        <CoverTile
                          key={row.work_id}
                          row={row}
                          path={covers.get(row.work_id)}
                          ticked={selected.has(row.work_id)}
                          ticking={ticks.chosen.length > 0}
                          onTick={(extend) => ticks.toggle(row.work_id, extend)}
                          actions={actionsFor(row)}
                          dropping={dropOn === row.work_id}
                          carried={props.carrying.has(row.work_id)}
                          kindNarrowed={props.kindNarrowed}
                          onSelect={props.onSelect}
                          onGrab={(event) => props.onGrab(event, row.work_id)}
                        />
                      ))}
                    </ul>
                  )}
                </section>
              )
            })}
          {sentinel !== undefined && <div ref={sentinel} aria-hidden className="h-8" />}
        </ScrollArea>
      </Panel>
      {twinDialog}
    </div>
  )
}

/** The table's headings as a line: each orders the tiles, and narrows them. */
function GalleryHead({
  sort,
  onReorder,
  columnFilters,
  onColumnFilters,
  asked,
  children,
}: Props & { children: ReactNode }) {
  const { t } = useTranslation()
  const offered = ALL_COLUMNS.filter((id) => {
    const spec = COLUMN_SPECS[id]
    return (
      OFFERED.includes(id) ||
      spec.sort === sort.column ||
      (spec.filter !== undefined && isColumnFiltered(columnFilters, spec.filter))
    )
  })
  return (
    <div
      role="group"
      aria-label={t('catalogue.galleryHead')}
      className="caption flex flex-wrap items-center gap-x-3.5 gap-y-1 border-b border-line px-3 py-1.5"
    >
      {children}
      {offered.map((id) => {
        const { sort: column, label } = COLUMN_SPECS[id]
        const name = t(label)
        return (
          <span key={id} className="inline-flex items-center gap-1">
            {column === null ? (
              <span>{name}</span>
            ) : (
              <TableSortButton
                column={column}
                sort={sort}
                onSortChange={() => onReorder(column)}
                title={t('catalogue.sortBy', { column: name })}
                className="caption"
              >
                {name}
              </TableSortButton>
            )}
            <ColumnFunnel
              column={id}
              filters={columnFilters}
              onChange={onColumnFilters}
              asked={asked}
              standing
            />
          </span>
        )
      })}
    </div>
  )
}

/** One work by its cover. */
function CoverTile({
  row,
  path,
  ticked,
  ticking,
  onTick,
  actions,
  dropping,
  carried,
  kindNarrowed,
  onSelect,
  onGrab,
}: {
  row: CatalogueRow
  path: string | undefined
  ticked: boolean
  /** Something is ticked: every box shows, not only the one under the pointer. */
  ticking: boolean
  onTick: (extend: boolean) => void
  actions: ComponentProps<typeof RowMenu>['actions']
  dropping: boolean
  carried: boolean
  kindNarrowed: boolean
  onSelect: CatalogueListProps['onSelect']
  onGrab: (event: PointerEvent<HTMLElement>) => void
}) {
  const { t } = useTranslation()
  const profile = useProfile()
  const wants = vocabularyOf(profile.config, row.kind).cover
  const menu = t('catalogue.rowMenu', { title: row.title })
  const opens = t(wants ? 'catalogue.openCover' : 'catalogue.openWork', { title: row.title })
  return (
    <RowContextMenu
      actions={actions}
      render={
        <Tile
          render={<li />}
          data-work-id={row.work_id}
          data-goes={`/works/${row.work_id}`}
          onPointerDown={onGrab}
          className={cn(
            'gap-1.5 rounded-md select-none',
            carried && 'opacity-50',
            dropping && 'bg-accent-soft outline-2 outline-accent outline-dashed',
          )}
        />
      }
    >
      <TileButton
        data-grab
        aria-label={opens}
        title={opens}
        selected={ticked}
        onClick={() => onSelect(row.work_id, wants ? 'cover' : undefined)}
        className="aspect-video items-center justify-center"
        // The work's own colours instead of a picture it has not got.
        style={path === undefined ? coverStyle(row.work_id, undefined) : undefined}
      >
        {path !== undefined && <Picture path={path} />}
      </TileButton>
      <span
        className={cn(
          'absolute start-1.5 top-1.5 inline-flex rounded-md border border-line bg-raise p-1 shadow-lift transition-opacity',
          !ticked &&
            !ticking &&
            'opacity-0 group-focus-within/tile:opacity-100 group-hover/tile:opacity-100 pointer-coarse:opacity-100',
        )}
      >
        <RowTick
          label={t('catalogue.select', { title: row.title })}
          checked={ticked}
          onToggle={onTick}
        />
      </span>
      <RowMenu actions={actions} label={menu} trigger={<TileAction label={menu} />} />

      <div className="flex min-w-0 items-center gap-1">
        <Button
          variant="link"
          title={row.title}
          onClick={() => onSelect(row.work_id)}
          className="min-w-0 flex-1 justify-start text-start text-text"
        >
          <span className="truncate font-semibold">{row.title}</span>
        </Button>
        <WorkRepeatMark workId={row.work_id} />
        <RowStar row={row} />
      </div>
      <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-xs text-faint">
        <span
          className={cn('whitespace-nowrap', row.cover_at === undefined && wants && 'text-warn')}
        >
          {row.cover_at !== undefined
            ? t('catalogue.coverChanged', { date: formatDay(row.cover_at) })
            : wants
              ? t('catalogue.noCover')
              : null}
        </span>
        {!kindNarrowed && (
          <span className="truncate">{labelOf(profile.config.work_kinds, row.kind)}</span>
        )}
        <MarksCell row={row} words />
      </div>
    </RowContextMenu>
  )
}

/** How tall a gallery's tile is drawn, at most, in CSS pixels - the shorter
 *  side of a picture shown whole in it: a column is at least 14rem and less
 *  than twice that wide, and its tile is 16:9 of it. */
const TILE_PICTURE = 252

/** The picture whole, never cropped: what is looked at is the cover - its
 *  small copy (v0.259, ADR 0154). */
function Picture({ path }: { path: string }) {
  const className = 'pointer-events-none size-full object-contain'
  return mediaKindOf(path) === 'clip' ? (
    <video src={fileSrc(path)} muted playsInline preload="metadata" className={className} />
  ) : (
    <img
      src={thumbSrc(path, TILE_PICTURE)}
      alt=""
      draggable={false}
      loading="lazy"
      decoding="async"
      className={className}
    />
  )
}
