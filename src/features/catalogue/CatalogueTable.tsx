import { useRef } from 'react'
import { useTranslation } from 'react-i18next'
import {
  loadWidths,
  MIN_COLUMN_WIDTH,
  saveWidths,
  type CatalogueRow,
  type ColumnFilters,
  type ColumnId,
  type Sort,
  type SortColumn,
} from '@/lib/catalogue'
import { useKeptScroll } from '@/lib/trail'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { measureColumns, useColumnWidths } from '@/components/ui/column-resize-handle'
import { EmptyState } from '@/components/ui/empty-state'
import { Panel } from '@/components/ui/panel'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Table, TableBody, TableCell, TableHead, TableHeader } from '@/components/ui/table'
import { RowMenu } from '@/components/RowMenu'
import { RowTick } from '@/components/RowTick'
import { CatalogueCell } from './CatalogueCell'
import { ColumnFunnel } from './ColumnFunnel'
import { ColumnHeader } from './ColumnHeader'
import {
  COLUMN_SPECS,
  MENU_WIDTH,
  SELECT_WIDTH,
  STUCK_HEADING,
  STUCK_LEFT_TICK,
  STUCK_RIGHT_MENU,
} from './columns'
import { GroupBand } from './GroupBand'
import { RowStar } from '@/components/RowStar'
import { GROUPLESS, useCatalogueList, type CatalogueListProps } from './useCatalogueList'
import { WorkRow } from './WorkRow'

interface Props extends CatalogueListProps {
  /** Every work, shown or not, by its id: what an original's derived works
   *  are, though the funnels hide them. */
  everyRow?: ReadonlyMap<string, CatalogueRow>
  columns: ColumnId[]
  sort: Sort
  onReorder: (column: SortColumn) => void
  columnFilters: ColumnFilters
  onColumnFilters: (next: ColumnFilters) => void
  /** What the query left, for the funnels to count in. */
  asked: CatalogueRow[]
  /** The table shows one kind of work: naming it on every row says nothing. */
  kindNarrowed: boolean
}

/**
 * The works, in a panel of their own.
 *
 * The panel holds the height the screen leaves it and scrolls inside, both
 * ways, on the line's overlay bar. Narrow, every column used to squeeze until
 * dates broke across two lines and a row stood three lines tall, and the last
 * columns and the row menu were simply beyond the edge; now the table is as
 * wide as its columns and slides sideways under the three cells that are held.
 * The sideways bar sits at the foot of the panel, where it can be reached from
 * the middle of two hundred rows, and the headings stay while the rows move
 * under them - the scroller is the table's own, so a sticky heading has
 * something to stick to.
 */
export function CatalogueTable(props: Props) {
  const { t } = useTranslation()
  const { rows, columns, sort, groupBy, selected, drop } = props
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

  // The widths a person dragged, per machine. The header row is measured the
  // moment the first drag begins, so the columns nobody touched keep the
  // width they had when the layout goes fixed - see the hook for why it must.
  const widths = useColumnWidths<ColumnId>({
    initial: loadWidths,
    onChange: saveWidths,
    fallback: (id) => COLUMN_SPECS[id].naturalWidth,
    minWidth: MIN_COLUMN_WIDTH,
  })
  const header = useRef<HTMLTableRowElement>(null)

  const statusShown = columns.includes('status')

  // Under fixed layout the title is the one column left without a width, so
  // it takes whatever the window has spare - unless it was sized by hand,
  // in which case the table is exactly as wide as its columns. The minimum
  // width keeps the title from being squeezed to nothing when the others
  // add up to more than the window: the table scrolls instead.
  const titleSized = widths.isHandSized('title')

  /*
   * Whether the title is held against the left edge.
   *
   * Only while it is the first column. It is the one column that cannot be
   * turned off, but it CAN be dragged along the row, and a held cell has to
   * name the distance it stops at - `left: 36px`, the tick's width. Dragged
   * into third place it would stop 36px from the edge with two columns
   * sliding underneath it, which is worse than not holding it at all. So the
   * hold follows the usual arrangement and lets go of an unusual one.
   */
  const titleStuck = columns[0] === 'title'
  const total =
    SELECT_WIDTH + MENU_WIDTH + columns.reduce((sum, id) => sum + (widths.widthOf(id) ?? 0), 0)
  const colWidth = (id: ColumnId): number | undefined => {
    if (!widths.sized) return undefined
    if (id === 'title' && !titleSized) return undefined
    return widths.widthOf(id)
  }

  const span = columns.length + 2
  const keptScroll = useKeptScroll('catalogue')

  return (
    // The box a drop from a folder is taken on: the panel's, which takes no
    // ref of its own.
    <div ref={surface} data-list="catalogue" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <Panel className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden ring-in">
        {/* Its place - both ways - is kept on the entry of the history, and
            found again coming back from a work (v0.194). */}
        <ScrollArea label={t('nav.catalogue')} className="flex-1" viewportRef={keptScroll}>
          {/* `min-width`, never `width`, once columns have been sized by hand.
            A table given an explicit width WIDER than the box it scrolls in
            takes that width as its own edge — and `sticky right-0` holds a
            cell against the edge of the TABLE, which in that case sits off
            screen. The row menu then travelled with the rows, which is the
            one thing holding it was for. `min-w-max` says the same thing
            without ever declaring an edge past the viewport: the table is as
            wide as its columns need and no wider, and the held cell stops at
            the right edge of the scrolling box, where the eye is. */}
          <Table
            className={cn('min-w-max', widths.sized && 'table-fixed')}
            style={widths.sized ? { minWidth: total } : undefined}
          >
            {/* The widths live on the columns, not the cells: one `<col>` per
              drawn column, and only while something was sized by hand - until
              then the browser lays the table out from its contents as it
              always did, and nothing here is in its way. */}
            <colgroup>
              <col style={widths.sized ? { width: SELECT_WIDTH } : undefined} />
              {columns.map((id) => (
                <col
                  key={id}
                  style={colWidth(id) === undefined ? undefined : { width: colWidth(id) }}
                />
              ))}
              <col style={widths.sized ? { width: MENU_WIDTH } : undefined} />
            </colgroup>
            {/* The headings stay while the rows move under them: a table long
              enough to need scrolling is one whose columns must remain named.
              On the panel's ground, which is what the rows slide under, and
              above the held cells of the body - a sticky heading is a layer
              of its own, and the rows' held tick and title (`z-1`) otherwise
              slid over its corner. dowel's `z-sticky` names a variable
              Tailwind does not make a class of, so the height is said here. */}
            <TableHead sticky className="z-3 bg-raise">
              <tr ref={header} className="caption">
                {/* The tick column carries the same side padding as every other
                  cell: with none, the box sat flush against the star in the
                  next one and the two read as one control. */}
                <TableHeader className={cn('w-9 pr-2 pl-3', STUCK_HEADING, 'left-0')}>
                  <Checkbox
                    checked={ticks.all}
                    // Some but not all: the box shows neither state, because it is
                    // neither, and clicking it takes the rest.
                    indeterminate={ticks.chosen.length > 0 && !ticks.all}
                    onCheckedChange={ticks.toggleAll}
                    aria-label={t('catalogue.selectAll')}
                  />
                </TableHeader>
                {columns.map((id) => {
                  const spec = COLUMN_SPECS[id]
                  return (
                    <ColumnHeader
                      key={id}
                      id={id}
                      sortable={spec.sort}
                      sort={sort}
                      onReorder={props.onReorder}
                      label={t(spec.label)}
                      align={spec.align}
                      width={spec.width}
                      funnel={
                        <ColumnFunnel
                          column={id}
                          filters={props.columnFilters}
                          onChange={props.onColumnFilters}
                          asked={props.asked}
                        />
                      }
                      widths={widths}
                      onMeasure={() => {
                        if (header.current) widths.measure(measureColumns<ColumnId>(header.current))
                      }}
                      stuck={id === 'title' && titleStuck}
                    />
                  )
                })}
                <TableHeader className={cn('w-18', STUCK_HEADING, 'right-0')} />
              </tr>
            </TableHead>
            {/* Nothing matched, and the headings stay above the gap.

              This used to return the empty state INSTEAD of the table, so
              narrowing a filter to nothing took the whole apparatus away with
              the rows - the funnel that was just used, and every other heading,
              vanished with them. What is left then looks less like an answer
              than like a screen that broke: the filter cannot be widened from
              the controls that set it, because they are gone. The table is the
              furniture; only its contents are missing. */}
            {rows.length === 0 && (
              <TableBody>
                <tr>
                  <td colSpan={span} className="p-0">
                    <EmptyState
                      variant="filtered"
                      title={t('empty.worksFiltered')}
                      body={t('empty.worksFilteredBody')}
                      action={
                        <Button onClick={props.onClearFilters}>{t('empty.clearFilters')}</Button>
                      }
                    />
                  </td>
                </tr>
              </TableBody>
            )}

            {rows.length > 0 &&
              blocks.map((block, blockIndex) => {
                const key = block.key ?? GROUPLESS
                const folded = folds(block.key)
                // A collection's band is a place the carried rows can land, as
                // its chip on the shelf below is: the album is right there.
                const landing =
                  drop !== null && groupBy === 'collection' && block.key !== null ? block.key : null

                return (
                  <TableBody key={key}>
                    {groupBy !== 'none' && (
                      <tr
                        className={cn(
                          'border-b border-line bg-softer',
                          landing !== null &&
                            drop?.over === landing &&
                            'bg-accent-soft forced-selected',
                        )}
                        {...(landing === null
                          ? {}
                          : { 'data-collection-drop': landing, ...drop?.target(landing) })}
                      >
                        {/* The whole band folds its block, not only its words: the
                          heading of a block is a row, and a row is pressed
                          anywhere along it. The count stays beside the words
                          rather than in the row's end: the band is as wide as
                          the table, and a table scrolled sideways would part
                          the two by a screen. */}
                        <td colSpan={span} className="px-1">
                          <GroupBand
                            label={groupLabel(block.key)}
                            count={block.rows.length}
                            folded={folded}
                            onToggle={() => props.onToggleGroup(key)}
                          />
                        </td>
                      </tr>
                    )}

                    {!folded &&
                      block.rows.slice(0, rooms[blockIndex] ?? 0).map((row) => (
                        <WorkRow
                          key={row.work_id}
                          workId={row.work_id}
                          dropping={dropOn === row.work_id}
                          actions={actionsFor(row)}
                          selected={selected.has(row.work_id)}
                          carried={props.carrying.has(row.work_id)}
                          onOpen={() => props.onSelect(row.work_id)}
                          onGrab={(event) => props.onGrab(event, row.work_id)}
                        >
                          <TableCell
                            className={cn('pr-2 pl-3', STUCK_LEFT_TICK)}
                            onClick={(event) => event.stopPropagation()}
                          >
                            <RowTick
                              label={t('catalogue.select', { title: row.title })}
                              checked={selected.has(row.work_id)}
                              onToggle={(extend) => ticks.toggle(row.work_id, extend)}
                            />
                          </TableCell>

                          {columns.map((id) => (
                            <CatalogueCell
                              key={id}
                              column={id}
                              row={row}
                              everyRow={props.everyRow}
                              onOpen={props.onSelect}
                              kindNarrowed={props.kindNarrowed}
                              statusShown={statusShown}
                              titleStuck={titleStuck}
                            />
                          ))}

                          {/* The star at the row's end, beside its menu (v0.197):
                              between the tick and the title it was a miss away
                              from either, and a press meant for the title took
                              a work's star away. The row's two ends are its
                              two other purposes - the tick picks, the end
                              acts - and its middle opens the work. */}
                          <TableCell className={cn('px-1 text-right', STUCK_RIGHT_MENU)}>
                            <span className="inline-flex items-center gap-2">
                              <RowStar row={row} />
                              <RowMenu
                                label={t('catalogue.rowMenu', { title: row.title })}
                                actions={actionsFor(row)}
                              />
                            </span>
                          </TableCell>
                        </WorkRow>
                      ))}
                  </TableBody>
                )
              })}
            {/* Where the next step of rows is fetched from: drawn after the last
              row while some are still waiting (v0.163). */}
            {sentinel !== undefined && (
              <TableBody>
                <tr ref={sentinel} aria-hidden>
                  <td colSpan={span} className="h-8" />
                </tr>
              </TableBody>
            )}
          </Table>
        </ScrollArea>
      </Panel>
      {twinDialog}
    </div>
  )
}
