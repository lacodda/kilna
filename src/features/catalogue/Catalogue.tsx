import type { MarkState } from '@/components/MarkMenuItems'
import { useMemo, useRef, useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import type { Collection, Label } from '@/lib/api/types'
import { unscheduleWorks } from '@/lib/api/releases'
import { useRepeatMarks } from '@/lib/repeats'
import { deleteWorks, markWorks, numberWorks, setWorksStatus } from '@/lib/api/works'
import { updateProfileConfig } from '@/lib/api/workspace'
import {
  columnsForKind,
  drawnColumns,
  readsPlaces,
  loadColumnsChosen,
  saveColumnsChosen,
  withIntroduced,
  countGaps,
  countRepeats,
  isNarrowed,
  loadColumnFilters,
  loadFilter,
  loadSort,
  moveColumn,
  saveColumnFilters,
  saveFilter,
  saveSort,
  toggleSort,
  withColumns,
  type CatalogueFilter,
  type ColumnFilters,
  type ColumnId,
  type GroupBy,
  type Sort,
  type SortColumn,
} from '@/lib/catalogue'
import { loadLook, saveLook, type Look } from '@/lib/catalogueLook'
import { labKind } from '@/lib/lab'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { announceEdited } from '@/lib/edited'
import { formatQuery, parseQuery, type Vocabulary } from '@/lib/searchQuery'
import { stagesOf } from '@/lib/stages'
import { axesOf } from '@/lib/vibe'
import { say } from '@/lib/toast'
import { announceDeleted } from '@/lib/trash'
import { useChipDrag } from '@/lib/useChipDrag'
import { usePlaces } from '@/lib/usePlaces'
import { allOf, say as sayLabel, useProfile } from '@/lib/useProfile'
import {
  addView,
  loadViews,
  removeView,
  saveViews,
  viewOf,
  type SavedView,
  type ViewShape,
} from '@/lib/views'
import { madeTab, type Tab } from '@/features/work/tabs'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { SkeletonList } from '@/components/ui/skeleton'
import { Frame } from '@/components/ui/frame'
import { Loaded } from '@/components/Loaded'
import { NewWorkDialog } from '@/components/NewWorkDialog'
import { NewCollectionDialog } from '@/features/collections/NewCollectionDialog'
import { useCollectionGestures } from '@/features/collections/useCollectionGestures'
import { useListening } from '@/features/listen/useListening'
import { BulkBar } from './BulkBar'
import { CarriedLabel } from '@/components/CarriedLabel'
import { CollectionShelf, NEW_COLLECTION } from './CollectionShelf'
import { CatalogueGallery } from './CatalogueGallery'
import { CatalogueTable } from './CatalogueTable'
import { CatalogueToolbar } from './CatalogueToolbar'
import { BatchMatcher } from '@/features/receiver/BatchMatcher'
import { PlacesFoot } from './PlacesFoot'
import { useShownRows } from './useShownRows'
import { useEntryState } from '@/lib/trail'

interface Props {
  /** Opens a work, optionally straight onto one of its tabs. */
  onSelect: (workId: string, tab?: Tab) => void
  /** The laboratory: only the experiments, under filters of their own. */
  lab?: boolean
}

/**
 * Every work there is — the only list in the app.
 *
 * It used to show what had been scored, beside a second list of everything on
 * the Works screen. Two lists of the same things is one too many, and the
 * mockup only ever had this one: adding, searching and filtering moved here in
 * v0.21 and the other screen went away.
 *
 * Laid out on the frame (ADR 0038): the toolbar's two rows stand at the top,
 * the table's panel takes the rest and scrolls inside, and the bar of bulk
 * actions stands at the foot while anything is ticked. This file holds the
 * state and the writes; what is drawn is in the files beside it.
 */
export function Catalogue({ onSelect, lab = false }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const profile = useProfile()
  // The laboratory is this list of one kind only (v1.36), whatever it is
  // narrowed by.
  const only = lab ? labKind(profile.config) : undefined
  const of = lab ? 'lab' : 'catalogue'
  const client = useQueryClient()
  // The kind the new-work dialog opens on, or null while it is closed.
  const [adding, setAdding] = useState<string | null>(null)
  // A batch of files being sorted into works, while the matcher is open:
  // what it opened with and the row it was dropped on (v0.177).
  const [sorting, setSorting] = useState<{ paths: string[]; workId: string | null } | null>(null)
  // Kept for the space rather than for the moment: leaving for a card and
  // coming back is the commonest thing anyone does here, and a filter that
  // does not survive it makes the catalogue hostile to its own use.
  const [filter, setFilterState] = useState<CatalogueFilter>(() => loadFilter(of))

  const setFilter = (next: CatalogueFilter) => {
    setFilterState(next)
    saveFilter(next, of)
  }
  // The header funnels: the same lifetime as the query filter, and beside it
  // rather than inside it, because the box writes the filter as one line and
  // a set of ticked stages has no place in the line.
  const [columnFilters, setColumnFiltersState] = useState<ColumnFilters>(() =>
    loadColumnFilters(of),
  )
  const setColumnFilters = (next: ColumnFilters) => {
    setColumnFiltersState(next)
    saveColumnFilters(next, of)
  }
  const [sort, setSort] = useState<Sort>(loadSort)
  // Which columns are shown is a fact about the craft, kept on the profile
  // since v0.50: a novel and a record are read down different columns.
  // The kind the table is narrowed to reads down its own columns, so the
  // list is derived from the filter rather than held once. What this screen
  // just chose is kept beside the profile's copy, by kind key ('' for no
  // kind): the table must not flick back to the old list between the click
  // and the profile coming back with the new one.
  const [chosenColumns, setChosenColumns] = useState<Record<string, ColumnId[]>>({})
  // Whether the columns v0.79 added may still be shown to a list stored
  // before them - see `withIntroduced`.
  const [columnsChosen, setColumnsChosen] = useState(loadColumnsChosen)
  const kind = only ?? filter.kind
  const kindKey = kind ?? ''
  const columns =
    chosenColumns[kindKey] ?? withIntroduced(columnsForKind(profile.config, kind), columnsChosen)

  const keepColumns = useAppMutation({
    mutationFn: ({ kind, next }: { kind: string | undefined; next: ColumnId[] }) =>
      updateProfileConfig(profile.id, {
        ...profile.config,
        ...withColumns(profile.config, kind, next),
      }),
    failure: 'toast.profileSaveFailed',
    refresh: refresh.profile,
  })

  const setColumns = (next: ColumnId[]) => {
    setChosenColumns((current) => ({ ...current, [kindKey]: next }))
    setColumnsChosen(true)
    saveColumnsChosen()
    keepColumns.mutate({ kind, next })
  }

  // Grouping is deliberately of the moment, like the filter and unlike the
  // sort: it is a way of interrogating the list today, and finding the
  // catalogue folded into blocks tomorrow reads as something being wrong.
  // The moment lasts as long as the entry of the history (v0.194): coming
  // back from a work finds the blocks and the folds as they were left, and
  // the catalogue opened anew from the rail starts unfolded.
  const [groupBy, setGroupByState] = useEntryState<GroupBy>('catalogue.groupBy', 'none')
  const [collapsed, setCollapsed] = useEntryState<ReadonlySet<string>>(
    'catalogue.collapsed',
    () => new Set(),
  )
  const setGroupBy = (next: GroupBy) => {
    setGroupByState(next)
    // Blocks from the previous grouping mean nothing under the new one, and a
    // block folded shut for a reason nobody remembers is just a row that went
    // missing.
    setCollapsed(new Set())
  }

  // Rows or covers (v0.235): how a person looks at the list, kept as the
  // sort is.
  const [look, setLookState] = useState<Look>(loadLook)
  const setLook = (next: Look) => {
    setLookState(next)
    saveLook(next)
  }

  const rows = useQuery(queries.catalogue())
  // The calendar's bookings, for the next release and whether it is ready.
  // Not waited for: the table draws without them and fills the two columns in.
  const releases = useQuery(queries.calendar())
  // Every work's mark of the guard of repeats: what the slice by repeats
  // narrows to, and what its chips count.
  const repeats = useRepeatMarks()
  const works = useMemo(
    () => (only === undefined ? rows.data : rows.data?.filter((row) => row.kind === only)),
    [rows.data, only],
  )
  const drawn = drawnColumns(columns, sort)
  const places = usePlaces(
    !readsPlaces(drawn, sort)
      ? []
      : kind === undefined
        ? profile.config.work_kinds.map((one) => one.key)
        : [kind],
  )
  const shown = useShownRows(works, releases.data, filter, columnFilters, sort, repeats, places)
  // What works can be put in, and the names `collection:` reads and writes.
  const collections = useQuery(queries.collections())
  const gestures = useCollectionGestures()
  // The works a new collection is being made for, while its dialog is open.
  const [makingFor, setMakingFor] = useState<string[] | null>(null)

  const kindCounts = new Map<string, number>()
  for (const row of works ?? []) kindCounts.set(row.kind, (kindCounts.get(row.kind) ?? 0) + 1)

  // Deliberately not remembered across a restart, unlike the sort: a selection
  // is about the click you are about to make, and finding rows still ticked
  // tomorrow is a way to act on the wrong ones.
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set())
  // What the bar acts on: the ticked rows that are on show. Narrowing a
  // ticked row out of sight takes it out of the batch - an action must never
  // reach a work nobody can see.
  const chosen = (shown?.visible ?? []).map((row) => row.work_id).filter((id) => selected.has(id))
  const clearSelection = () => setSelected(new Set())
  const listening = useListening()

  // Rows carried onto a collection (#110): the ticked ones when the row
  // picked up is one of them, that row alone otherwise - the way a file
  // manager carries a selection. The collection is the shelf's chip or, while
  // grouped by collection, the album's band.
  const [over, setOver] = useState<string | null>(null)
  // A carry let go where it began still ends in a click on the row, and that
  // click must not open the work that was only being moved.
  const carried = useRef(false)
  const carryOf = (workId: string): string[] => (chosen.includes(workId) ? chosen : [workId])
  const putIn = (collection: Collection, workIds: string[]) =>
    gestures.add.mutate({ collection, workIds }, { onSuccess: clearSelection })
  const carry = useChipDrag({
    onDrop: (workId, target) => {
      setOver(null)
      carried.current = true
      window.setTimeout(() => {
        carried.current = false
      }, 0)
      const place = target?.closest<HTMLElement>('[data-collection-drop]')?.dataset.collectionDrop
      if (place === undefined) return
      if (place === NEW_COLLECTION) {
        setMakingFor(carryOf(workId))
        return
      }
      const collection = collections.data?.find((one) => one.id === place)
      if (collection !== undefined) putIn(collection, carryOf(workId))
    },
  })
  const carrying = new Set(carry.dragging === null ? [] : carryOf(carry.dragging.id))
  // A craft with no kind of collection and no collection has nowhere to carry
  // a row to, and a press there stays a click.
  const canCarry = (collections.data?.length ?? 0) > 0 || profile.config.collection_kinds.length > 0
  const grab = (event: React.PointerEvent<HTMLElement>, workId: string) => {
    // The controls inside a row answer their own presses: a tick, the stage,
    // the row's menu.
    const inside = (event.target as Element).closest(
      'button, a, input, [role="checkbox"], [role="slider"]',
    )
    // A cover is a button whole, and is what its tile is picked up by.
    const held = inside === null || inside.matches('[data-grab]')
    if (canCarry && held) carry.begin(event, workId)
  }
  const dropTarget = (key: string) => ({
    onPointerEnter: () => setOver(key),
    onPointerLeave: () => setOver((current) => (current === key ? null : current)),
  })
  const open: Props['onSelect'] = (workId, tab) => {
    if (!carried.current) onSelect(workId, tab)
  }

  const remove = useAppMutation({
    // One call, not one per work: a loop here left the journal with a line
    // apiece and could stop halfway with nothing to say where.
    mutationFn: (workIds: readonly string[]) => deleteWorks([...workIds]),
    failure: 'toast.workSaveFailed',
    onSuccess: (discarded) => {
      clearSelection()
      announceDeleted({
        client,
        deletionIds: discarded.entries,
        message: t('catalogue.deleted', { count: discarded.entries.length }),
        refresh: [keys.works, keys.catalogue, keys.workspace],
      })
      say.skipped(discarded.skipped)
    },
  })

  // What a batch did, with the way back when it did anything (v0.232): the
  // log is asked, and a batch that changed nothing wrote nothing in it, so the
  // offer would be of whatever came before.
  const saidBatch = (outcome: { changed: number }, message: string) => {
    if (outcome.changed === 0) say.info(message)
    else announceEdited({ client, message, refresh: [] })
  }

  // The catalogue reloads either way, so both of these report a count rather
  // than patching rows: what a person wants told is how many it reached, and
  // "skipped" is why the number can be smaller than what they ticked.
  const restatus = useAppMutation({
    mutationFn: ({ workIds, status }: { workIds: readonly string[]; status: string }) =>
      setWorksStatus([...workIds], status),
    failure: 'toast.workSaveFailed',
    refresh: [keys.works, keys.catalogue, keys.workspace],
    onSuccess: (outcome) => {
      clearSelection()
      saidBatch(outcome, t('catalogue.bulk.statusSet', { count: outcome.changed }))
      say.skipped(outcome.skipped)
    },
  })

  // Codes for the ticked works that have none (ADR 0059): the folder each
  // is found by is named after its code, so the folders are asked again.
  const renumber = useAppMutation({
    mutationFn: ({ workIds, field }: { workIds: readonly string[]; field: string }) =>
      numberWorks(field, [...workIds]),
    failure: 'toast.workSaveFailed',
    refresh: [keys.works, keys.catalogue, keys.workspace, keys.folders],
    onSuccess: (outcome) => {
      clearSelection()
      saidBatch(outcome, t('catalogue.bulk.numbered', { count: outcome.changed }))
      say.skipped(outcome.skipped)
    },
  })

  // A mark raised on the ticked works or taken off them, as one gesture.
  const remark = useAppMutation({
    mutationFn: ({
      workIds,
      mark,
      raised,
    }: {
      workIds: readonly string[]
      mark: string
      raised: boolean
    }) => markWorks([...workIds], mark, raised),
    failure: 'toast.workSaveFailed',
    refresh: [keys.works, keys.catalogue],
    onSuccess: (outcome, { mark, raised }) => {
      const label = (profile.config.marks ?? []).find((one) => one.key === mark)?.label
      const words = { count: outcome.changed, mark: label === undefined ? mark : sayLabel(label) }
      saidBatch(
        outcome,
        t(raised ? 'catalogue.bulk.markRaised' : 'catalogue.bulk.markCleared', words),
      )
      say.skipped(outcome.skipped)
    },
  })

  const unschedule = useAppMutation({
    mutationFn: (workIds: readonly string[]) => unscheduleWorks([...workIds]),
    failure: 'toast.workSaveFailed',
    refresh: refresh.works,
    onSuccess: (outcome) => {
      clearSelection()
      saidBatch(outcome, t('catalogue.bulk.unscheduled', { count: outcome.changed }))
      say.skipped(outcome.skipped)
    },
  })

  const reorder = (column: SortColumn) => {
    const next = toggleSort(sort, column)
    setSort(next)
    saveSort(next)
  }

  // The profile's own words, which the query box resolves values against so
  // `tier:Picture` works as well as `tier:pic`.
  const said = (word: { key: string; label: Label }) => ({
    key: word.key,
    label: sayLabel(word.label),
  })
  const vocabulary: Vocabulary = {
    statuses: allOf(profile.config, 'statuses').map((entry) => ({
      ...entry,
      label: sayLabel(entry.label),
    })),
    kinds: profile.config.work_kinds.map((entry) => ({ ...entry, label: sayLabel(entry.label) })),
    tiers: allOf(profile.config, 'tiers').map((entry) => ({
      ...entry,
      label: sayLabel(entry.label),
    })),
    stages: stagesOf(profile.config).map((entry) => ({ ...entry, label: sayLabel(entry.label) })),
    collections: (collections.data ?? []).map((one) => ({ key: one.id, label: one.title })),
    // The three lines of a vibe, in the profile's own words (FR-02).
    moods: axesOf(profile.config)?.moods.map(said),
    characters: axesOf(profile.config)?.characters.map(said),
    complexities: axesOf(profile.config)?.complexities.map(said),
  }

  // What the box shows. Held apart from the filter rather than derived from it,
  // because a half-typed `tier:cl` has no filter to be derived from and must
  // still stay on screen while it is being typed.
  const [query, setQuery] = useState(() => formatQuery(filter, vocabulary))
  const [unknown, setUnknown] = useState<{ field: string; value: string }[]>([])
  // A collection is written by its name, and the names may arrive after the
  // line was first written - opening the catalogue from a collection's page
  // on a cold start. The line written with the id is then said again with
  // the name, once, unless it has been typed over since.
  const [named, setNamed] = useState(collections.data !== undefined)
  if (!named && collections.data !== undefined) {
    setNamed(true)
    if (filter.collection !== undefined && query === formatQuery(filter)) {
      setQuery(formatQuery(filter, vocabulary))
    }
  }

  const runQuery = (line: string) => {
    setQuery(line)
    const parsed = parseQuery(line, vocabulary)
    setUnknown(parsed.unknown)
    // The gap chips are not part of the line, so they survive it: they have
    // their own row of controls and clearing the box must not turn them off.
    setFilter({
      ...parsed.filter,
      search: parsed.text === '' ? undefined : parsed.text,
      gap: filter.gap,
      repeats: filter.repeats,
    })
  }

  // A chip writes the filter and the box has to follow, or the two ways of
  // narrowing would show different things about the same table.
  const setFromControl = (change: Partial<CatalogueFilter>) => {
    const next = { ...filter, ...change }
    setFilter(next)
    setQuery(formatQuery(next, vocabulary))
    setUnknown([])
  }

  const [views, setViewsState] = useState<SavedView[]>(loadViews)

  const setViews = (next: SavedView[]) => {
    setViewsState(next)
    saveViews(next)
  }

  const shape: ViewShape = { filter, sort, groupBy, look }

  const openView = (view: SavedView) => {
    // A view of the songs, opened among the experiments, would show nothing.
    const its = only === undefined ? view.filter : { ...view.filter, kind: undefined }
    setFilter(its)
    setQuery(formatQuery(its, vocabulary))
    setUnknown([])
    setSort(view.sort)
    saveSort(view.sort)
    setGroupBy(view.groupBy)
    if (view.look !== undefined) setLook(view.look)
    // A view puts the catalogue back exactly as it was, and a funnel left
    // over from before would make it a different question.
    setColumnFilters({})
  }

  const clearFilters = () => {
    setFilter({})
    setColumnFilters({})
    setQuery('')
    setUnknown([])
  }

  const busy =
    restatus.isPending ||
    renumber.isPending ||
    remark.isPending ||
    unschedule.isPending ||
    remove.isPending
  // Whether a mark is on every ticked work, on some or on none: the bulk
  // bar's menu shows the dash for some.
  const chosenRows = (shown?.visible ?? []).filter((row) => selected.has(row.work_id))
  const markOf = (key: string): MarkState => {
    const carrying = chosenRows.filter((row) => row.marks.includes(key)).length
    return carrying === 0 ? false : carrying === chosenRows.length ? true : 'some'
  }

  return (
    <Frame
      head={
        <CatalogueToolbar
          filter={filter}
          onControl={setFromControl}
          onGap={(gap) => setFilter({ ...filter, gap })}
          onRepeats={(repeats) => setFilter({ ...filter, repeats })}
          query={query}
          onQuery={runQuery}
          unknown={unknown[0]}
          views={views}
          shape={shape}
          onOpenView={openView}
          onSaveView={(name) => setViews(addView(views, viewOf(name, shape)))}
          onRemoveView={(id) => setViews(removeView(views, id))}
          columns={columns}
          onColumns={setColumns}
          onMoveColumn={(id, to) => setColumns(moveColumn(columns, id, to))}
          groupBy={groupBy}
          onGroupBy={setGroupBy}
          look={look}
          onLook={setLook}
          kinds={only === undefined}
          kindCounts={kindCounts}
          // Of the rows with their releases: one slice is about those.
          gapCounts={shown === undefined ? undefined : countGaps(shown.all, shown.media)}
          repeatCounts={works === undefined ? undefined : countRepeats(works, repeats)}
          shown={shown?.visible.length}
          total={shown?.all.length}
          narrowed={isNarrowed(filter, columnFilters)}
          chosen={chosen.length}
          onClearFilters={clearFilters}
          onSortFiles={() => setSorting({ paths: [], workId: null })}
          onPairs={lab ? undefined : () => void navigate(`/pairs/${filter.kind ?? ''}`)}
        />
      }
      foot={
        carry.dragging !== null ? (
          <CollectionShelf
            collections={collections.data ?? []}
            count={carrying.size}
            over={over}
            target={dropTarget}
          />
        ) : chosen.length === 0 ? (
          kind !== undefined &&
          drawn.includes('place') && (
            <PlacesFoot
              rows={shown?.visible ?? []}
              onAgain={(ids) => void navigate(`/calibration/${kind}?works=${ids.join(',')}`)}
            />
          )
        ) : (
          <BulkBar
            workIds={chosen}
            busy={busy}
            collections={collections.data ?? []}
            onSetStatus={(status) => restatus.mutate({ workIds: chosen, status })}
            markOf={markOf}
            onMark={(mark, raised) => remark.mutate({ workIds: chosen, mark, raised })}
            onNumber={(field) => renumber.mutate({ workIds: chosen, field })}
            onUnschedule={() => unschedule.mutate(chosen)}
            onToCollection={(collection) => putIn(collection, chosen)}
            onToNewCollection={() => setMakingFor(chosen)}
            onListen={() =>
              void listening.put(
                chosenRows.map((row) => ({ workId: row.work_id, title: row.title })),
                'end',
              )
            }
            onDelete={() => remove.mutate(chosen)}
            onClear={clearSelection}
          />
        )
      }
    >
      {/* An empty profile and an over-narrow filter look the same and mean
          opposite things: one asks you to write something, the other to stop
          hiding it. The first is this invitation; the second is drawn inside
          the table, under headings that stay. */}
      <Loaded
        query={rows}
        fill
        skeleton={<SkeletonList rows={6} />}
        isEmpty={() => works?.length === 0}
        emptyState={
          <EmptyState
            title={t(lab ? 'empty.labTitle' : 'empty.worksTitle')}
            body={t(lab ? 'empty.labBody' : 'empty.worksBody')}
            action={
              <Button
                variant="primary"
                size="sm"
                onClick={() => setAdding(only ?? profile.config.work_kinds[0]?.key ?? null)}
              >
                {t(lab ? 'empty.labAction' : 'empty.worksAction')}
              </Button>
            }
            className="flex-1"
          />
        }
      >
        {() => {
          if (shown === undefined) return null
          const list = {
            rows: shown.visible,
            asked: shown.asked,
            columns: drawn,
            sort,
            onReorder: reorder,
            columnFilters,
            onColumnFilters: setColumnFilters,
            groupBy,
            collapsed,
            onToggleGroup: (key: string) => {
              const next = new Set(collapsed)
              if (!next.delete(key)) next.add(key)
              setCollapsed(next)
            },
            kindNarrowed: kind !== undefined,
            selected,
            onSelectionChange: setSelected,
            onSelect: open,
            onDelete: (workIds: readonly string[]) => remove.mutate(workIds),
            onClearFilters: clearFilters,
            onGrab: grab,
            carrying,
            drop: carry.dragging === null ? null : { over, target: dropTarget },
            onSortFiles: (paths: string[], workId: string | null) => setSorting({ paths, workId }),
          }
          return look === 'gallery' ? (
            <CatalogueGallery {...list} />
          ) : (
            <CatalogueTable
              {...list}
              everyRow={new Map(shown.all.map((one) => [one.work_id, one]))}
            />
          )
        }}
      </Loaded>

      {carry.dragging !== null && (
        <CarriedLabel
          pointer={carry.dragging.pointer}
          label={
            carrying.size === 1
              ? (rows.data?.find((row) => row.work_id === carry.dragging?.id)?.title ?? '')
              : t('catalogue.chosen', { count: carrying.size })
          }
        />
      )}

      <NewCollectionDialog
        open={makingFor !== null}
        onOpenChange={(next) => {
          if (!next) setMakingFor(null)
        }}
        workIds={makingFor ?? []}
        onMade={clearSelection}
      />

      {/* A heap of files from Downloads sorted into the works (v0.157):
          opened from the toolbar, or by files dropped on the table (v0.177). */}
      {sorting !== null && (
        <BatchMatcher
          collectionId={null}
          dropped={sorting.paths.length === 0 ? undefined : sorting}
          onClose={() => setSorting(null)}
        />
      )}

      {/* The empty catalogue's way out: the same dialog the title bar's New
          opens, on the first kind, with the kind a field inside it. */}
      <NewWorkDialog
        kind={adding}
        onClose={() => setAdding(null)}
        // In its first version's editor, not where the last of its kind was left.
        onCreated={(work) => onSelect(work.id, madeTab(profile.config, work.kind))}
      />
    </Frame>
  )
}
