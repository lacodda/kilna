import { useRef, useState, type ReactNode, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { groupRows, type CatalogueRow, type Group, type GroupBy } from '@/lib/catalogue'
import { openWorkFolder } from '@/lib/api/folders'
import { sayAlreadyThere } from '@/lib/bring'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { say } from '@/lib/toast'
import { useListOrder } from '@/lib/trail'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { allOf, labelOf, useProfile } from '@/lib/useProfile'
import type { RowAction } from '@/components/RowMenu'
import { useBringing } from '@/components/useBringing'
import { useDesktopDrop, type DropPoint } from '@/components/useDesktopDrop'
import type { Tab } from '@/features/work/tabs'

/** What the catalogue hands whichever look draws it: the rows on show and what
 * can be done to them. */
export interface CatalogueListProps {
  rows: CatalogueRow[]
  groupBy: GroupBy
  collapsed: ReadonlySet<string>
  onToggleGroup: (key: string) => void
  selected: ReadonlySet<string>
  onSelectionChange: (next: ReadonlySet<string>) => void
  onSelect: (workId: string, tab?: Tab) => void
  onDelete: (workIds: readonly string[]) => void
  onClearFilters: () => void
  /** The press on a row that may become a carry into a collection. */
  onGrab: (event: React.PointerEvent<HTMLElement>, workId: string) => void
  /** The rows in the air, dimmed where they stood. */
  carrying: ReadonlySet<string>
  /** While rows are carried, a collection's band takes them too - the
   *  handlers it wears and the one the pointer is over. */
  drop: { over: string | null; target: (key: string) => DropHandlers } | null
  /** Files dropped from a folder that are a batch to sort rather than one
   *  file for one row (v0.177): with the work whose row they landed on. */
  onSortFiles?: (paths: string[], workId: string | null) => void
}

interface DropHandlers {
  onPointerEnter: () => void
  onPointerLeave: () => void
}

interface CatalogueList {
  /** The box a drop from a folder is taken on. */
  surface: RefObject<HTMLDivElement | null>
  /** The work a file is being held over. */
  dropOn: string | null
  twinDialog: ReactNode
  blocks: Group<CatalogueRow>[]
  /** Whether a block is folded shut. */
  folds: (key: string | null) => boolean
  /** How many rows each block may draw. */
  rooms: number[]
  /** Where the next step of rows is fetched from; nothing once all are drawn. */
  sentinel: ((node: Element | null) => void) | undefined
  groupLabel: (key: string | null) => string
  actionsFor: (row: CatalogueRow) => RowAction[]
  chosen: string[]
  allChosen: boolean
  toggleRow: (workId: string, extend: boolean) => void
  toggleAll: () => void
}

/** The key standing in for "no value", which a `Map` cannot hold as `null`. */
export const GROUPLESS = ' none'

/**
 * The catalogue as a list, however it is drawn (v0.235): its blocks and how
 * much of them is on the page, what is ticked and how a tick reaches, what a
 * row can do, where a dropped file lands. The table held all of it until the
 * gallery needed the same, and a list ticked one way in one look and another
 * way in the other would be two lists.
 */
export function useCatalogueList({
  rows,
  groupBy,
  collapsed,
  selected,
  onSelectionChange,
  onSelect,
  onDelete,
  onSortFiles,
}: CatalogueListProps): CatalogueList {
  const { t } = useTranslation()
  const profile = useProfile()
  // The names of the collections' blocks; only asked while grouped by them.
  const collections = useQuery({ ...queries.collections(), enabled: groupBy === 'collection' })

  // Where the last plain tick landed, so a shift-click has something to reach
  // back to. A ref rather than state: it changes what the *next* click means
  // and nothing on screen depends on it.
  const anchor = useRef<string | null>(null)

  // Files dropped from a folder onto a row are attached to its work (v0.172,
  // wish 8077 p.6) - the work under the pointer, lit while they are held over
  // it. Until then a drop on the catalogue landed nowhere: the files went in
  // only from an open card's Files tab.
  //
  // Since v0.177 (FR-21, wish 8231 p.1) only one file goes straight onto a
  // row. Several at once are a heap from Downloads - takes and covers of
  // different works - and open the matcher, as one file dropped beside the
  // rows does; the row they landed on is the work for what nothing else
  // places. A drop on a dialog over the table is the dialog's.
  const surface = useRef<HTMLDivElement>(null)
  const [dropOn, setDropOn] = useState<string | null>(null)
  const rowAt = (point: DropPoint): string | null =>
    document
      .elementFromPoint(point.x, point.y)
      ?.closest<HTMLElement>('[data-work-id]')
      ?.getAttribute('data-work-id') ?? null
  // A file the space already has comes in no second time (v0.190), or as
  // the person says where the space asks (v0.191).
  const { bring: attachTo, dialog: twinDialog } = useBringing({
    failure: 'files.attachFailed',
    refresh: [keys.covers, keys.catalogue, ['assets']],
    onTold: (told, { asset }) => {
      if (told.there.length > 0) {
        sayAlreadyThere(told)
        return
      }
      if (told.attached.length === 0) return
      say.ok(
        t('catalogue.droppedOn', {
          count: told.attached.length,
          title: rows.find((row) => row.work_id === asset.work_id)?.title ?? '',
        }),
      )
    },
  })
  useDesktopDrop(
    surface,
    (sources, point) => {
      if (!surface.current?.contains(document.elementFromPoint(point.x, point.y) ?? null)) return
      const workId = rowAt(point)
      if (workId !== null && (sources.length === 1 || onSortFiles === undefined))
        attachTo.mutate({ sources, asset: { work_id: workId } })
      else onSortFiles?.(sources, workId)
    },
    { onHover: (point) => setDropOn(point === null ? null : rowAt(point)) },
  )

  const blocks = groupRows(rows, groupBy)

  // The label a block carries. A status or tier the profile has since dropped
  // still names its block by its bare key rather than vanishing — the works are
  // real even when the vocabulary moved on.
  const groupLabel = (key: string | null) => {
    if (key === null) {
      return groupBy === 'collection' ? t('catalogue.groupLoose') : t('catalogue.groupNone')
    }
    switch (groupBy) {
      case 'status':
        return labelOf(allOf(profile.config, 'statuses'), key)
      case 'tier':
        return labelOf(allOf(profile.config, 'tiers'), key)
      default:
        return collections.data?.find((collection) => collection.id === key)?.title ?? key
    }
  }

  // Only what is on screen can be ticked by the header box: filtering something
  // out and then selecting "all" must not reach it.
  const shownIds = rows.map((row) => row.work_id)
  // A long catalogue is drawn a step at a time as it is scrolled (v0.163):
  // rows past the window wait for the sentinel after the last drawn one. The
  // window counts the rows that would be drawn - a folded group's are not.
  const folds = (key: string | null) => groupBy !== 'none' && collapsed.has(key ?? GROUPLESS)
  const visibleCount = blocks.reduce((sum, one) => sum + (folds(one.key) ? 0 : one.rows.length), 0)
  const { shown: windowShown, sentinel } = useGrowingWindow(visibleCount, 'catalogue')
  // How many rows each block may draw, the window shared out in order.
  const rooms = blocks.reduce<number[]>((out, one, index) => {
    const used = out.reduce((sum, room, at) => sum + (folds(blocks[at]!.key) ? 0 : room), 0)
    out[index] = folds(one.key) ? 0 : Math.max(0, Math.min(one.rows.length, windowShown - used))
    return out
  }, [])
  const chosen = shownIds.filter((id) => selected.has(id))
  const allChosen = chosen.length > 0 && chosen.length === shownIds.length
  // The rows in the order they stand, block by block, for a card opened from
  // one to walk to the next (v0.196). A folded block's are not on show.
  useListOrder(
    'catalogue',
    blocks.flatMap((one) => (folds(one.key) ? [] : one.rows.map((row) => row.work_id))),
  )

  const toggleRow = (workId: string, extend: boolean) => {
    const next = new Set(selected)

    // Shift-click takes everything between, in the order the table is showing —
    // which is the order a person sees and means, not the order the ids happen
    // to be in.
    const from = anchor.current
    if (extend && from !== null && from !== workId) {
      const start = shownIds.indexOf(from)
      const end = shownIds.indexOf(workId)
      if (start !== -1 && end !== -1) {
        const [lo, hi] = start < end ? [start, end] : [end, start]
        // The anchor's own state decides the run: dragging out of a selection
        // clears the span, dragging out of an empty one fills it.
        const adding = selected.has(from)
        for (const id of shownIds.slice(lo, hi + 1)) {
          if (adding) next.add(id)
          else next.delete(id)
        }
        onSelectionChange(next)
        return
      }
    }

    if (!next.delete(workId)) next.add(workId)
    anchor.current = workId
    onSelectionChange(next)
  }

  const toggleAll = () => onSelectionChange(new Set(allChosen ? [] : shownIds))

  // One list, read by both ways into a row: the three dots and the right
  // click. Written once so the two can never come to disagree about what a
  // row can do.
  const actionsFor = (row: CatalogueRow): RowAction[] => [
    {
      key: 'score',
      label: t('catalogue.action.score'),
      onSelect: () => onSelect(row.work_id, 'score'),
    },
    {
      key: 'schedule',
      label: t('catalogue.action.schedule'),
      onSelect: () => onSelect(row.work_id, 'overview'),
    },
    // The work's folder on disk, from the row as from the card (FR-04):
    // made if it is not there, and opened. A work whose folder cannot be
    // named - no media folder on this machine - is told why.
    {
      key: 'folder',
      label: t('folder.openFolder'),
      onSelect: () => {
        openWorkFolder(row.work_id).catch((cause: unknown) => say.failed(cause))
      },
    },
    {
      key: 'delete',
      label: t('catalogue.action.delete'),
      danger: true,
      onSelect: () => onDelete([row.work_id]),
    },
  ]

  return {
    surface,
    dropOn,
    twinDialog,
    blocks,
    folds,
    rooms,
    sentinel: windowShown < visibleCount ? sentinel : undefined,
    groupLabel,
    actionsFor,
    chosen,
    allChosen,
    toggleRow,
    toggleAll,
  }
}
