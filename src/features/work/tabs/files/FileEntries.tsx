import {
  cloneElement,
  useEffect,
  useRef,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactElement,
  type ReactNode,
} from 'react'
import { useTranslation } from 'react-i18next'
import {
  BookImage,
  CircleCheck,
  Clapperboard,
  Cloud,
  CloudCheck,
  CloudDownload,
  CloudExclamationPoint,
  CloudSync,
  CloudUpload,
  File,
  FileX,
  Film,
  Image as ImageIcon,
  Images,
  Link2,
  Music,
  Play,
} from 'lucide-react'
import type {
  FileCategory,
  FileEntry,
  FileGroup,
  FileRole,
  FileView,
  FilesLook,
  SortBy,
} from '@/lib/fileList'
import { thumbSrc } from '@/lib/api/assets'
import { isGhost, mayHavePicture, watchForPicture } from '@/lib/cloud'
import { humanError } from '@/lib/errors'
import { formatBytes, formatMoment } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
  TableSortHeader,
} from '@/components/ui/table'
import type { Sort } from '@/components/ui/table-sort'
import { TileButton } from '@/components/ui/tile-button'
import { MediaPreview } from '@/components/MediaPreview'
import { RowContextMenu, type RowAction } from '@/components/RowMenu'
import { FOLDER_DROP, useCarry } from '@/features/work/coverCarry'

interface Props {
  groups: FileGroup[]
  view: FileView
  /** How the files are sorted, for the table's headings to show and change
   *  - the one sort the toolbar has too. */
  sort?: Pick<FilesLook, 'sort' | 'descending'>
  /** A heading pressed: sort by its column, or the other way round. */
  onSort?: (sort: Pick<FilesLook, 'sort' | 'descending'>) => void
  /** What a group is called. */
  headingOf: (group: FileGroup) => string
  /** A heading that is a path - a folder's name - is set in the mono face. */
  pathHeadings?: boolean
  onOpen: (entry: FileEntry) => void
  /** What opening a file does, said for the control that does it. */
  openLabel: (entry: FileEntry) => string
  /** What else can be done with a file: the buttons beside it. */
  actions?: (entry: FileEntry) => ReactNode
  /** Everything that can be done with a file, by name: the menu a right
   *  click on it opens. */
  menu?: (entry: FileEntry) => RowAction[]
  /** The file the card's player has on, by its path: it is marked, so the
   *  one that is heard is seen among forty. */
  playing?: string | null
  /** Where a file lies, in words: a column of the list and the table, and
   *  said on a tile's name (v0.189). */
  whereOf?: (entry: FileEntry) => string
  /** What a group's heading offers for the whole of it: the space's own
   *  copies moved into the work's folder at once. */
  headingAction?: (group: FileGroup) => ReactNode
  /** A press on a file that is there: a picture carried onto the cover, any
   *  file carried out of the window (v0.202). */
  onPress?: (entry: FileEntry, event: ReactPointerEvent) => void
  /** The files chosen to do something to all at once, by key (v0.201). */
  selected?: ReadonlySet<string>
  /** A file chosen or let go of: by its box, or by a press with Ctrl held -
   *  one more - or Shift - the run from the last one chosen. Without it the
   *  files are opened only, and no box is drawn. */
  onSelect?: (entry: FileEntry, how: Choosing) => void
}

/** How a file is chosen: it alone changes, or the run up to it does. */
export type Choosing = 'toggle' | 'range'

const CATEGORY_ICON: Record<FileCategory, typeof File> = {
  image: ImageIcon,
  audio: Music,
  video: Film,
  other: File,
}

/**
 * A work's files, in groups, drawn one of four ways (FR-14): large icons,
 * tiles, a list, or a table with the size and the date.
 *
 * One drawing for the files attached to the work and the files in its folder
 * on disk: what differs between them - what opening one does, what else can
 * be done with it - is handed in, and how a file looks is not.
 */
export function FileEntries({
  groups,
  view,
  sort,
  onSort,
  headingOf,
  pathHeadings = false,
  onOpen,
  openLabel,
  actions,
  menu,
  playing,
  whereOf,
  headingAction,
  onPress,
  selected,
  onSelect,
}: Props) {
  const one = { onOpen, openLabel, actions, menu, playing, whereOf, onPress, selected, onSelect }
  // The table is one, with the groups as rows of it (v0.172): a table of its
  // own per group could not be sorted by its headings, and its columns lined
  // up from one group to the next only by being given fixed widths.
  if (view === 'table') {
    return (
      <EntryTable
        groups={groups}
        headingOf={headingOf}
        pathHeadings={pathHeadings}
        headingAction={headingAction}
        sort={sort}
        onSort={onSort}
        {...one}
      />
    )
  }
  return (
    <div className="flex flex-col gap-3">
      {groups.map((group) => (
        <section
          key={group.key}
          className="relative flex flex-col gap-2 rounded-md"
          {...folderDrop(group)}
        >
          <FolderDropMark group={group} ring />
          <div className="flex min-w-0 items-center gap-2">
            <h3
              className={cn(
                'caption',
                pathHeadings &&
                  group.by === 'place' &&
                  isFolder(group.key) &&
                  'font-mono normal-case',
              )}
            >
              {headingOf(group)} · {group.entries.length}
            </h3>
            {headingAction?.(group)}
          </div>
          {view === 'list' ? (
            <ul className="flex flex-col">
              {group.entries.map((entry) => (
                <EntryRow key={entry.key} entry={entry} {...one} />
              ))}
            </ul>
          ) : (
            <ul
              className={cn(
                'grid gap-2.5',
                view === 'large'
                  ? 'grid-cols-[repeat(auto-fill,minmax(240px,1fr))]'
                  : 'grid-cols-[repeat(auto-fill,minmax(168px,1fr))]',
              )}
            >
              {group.entries.map((entry) => (
                <EntryTile key={entry.key} entry={entry} large={view === 'large'} {...one} />
              ))}
            </ul>
          )}
        </section>
      ))}
    </div>
  )
}

type One = Pick<
  Props,
  | 'onOpen'
  | 'openLabel'
  | 'actions'
  | 'menu'
  | 'playing'
  | 'whereOf'
  | 'onPress'
  | 'selected'
  | 'onSelect'
> & {
  entry: FileEntry
}

/** A press on a file: with Ctrl held it is chosen or let go of, with Shift
 *  the run up to it is; else it is opened (v0.201). */
function press(
  entry: FileEntry,
  event: ReactMouseEvent,
  onOpen: Props['onOpen'],
  onSelect: Props['onSelect'],
) {
  if (onSelect !== undefined && (event.ctrlKey || event.metaKey || event.shiftKey)) {
    event.preventDefault()
    onSelect(entry, event.shiftKey ? 'range' : 'toggle')
    return
  }
  onOpen(entry)
}

/**
 * The box a file is chosen by (v0.201). The change carries no modifier, so
 * the press does: the box hands it over before it changes, and a tick by
 * the keyboard, which has no press, is one file.
 */
function ChooseBox({
  entry,
  selected,
  onSelect,
  className,
}: Pick<One, 'entry' | 'selected' | 'onSelect'> & { className?: string }) {
  const { t } = useTranslation()
  const extending = useRef(false)
  if (onSelect === undefined) return null
  return (
    <Checkbox
      checked={selected?.has(entry.key) ?? false}
      aria-label={t('files.select.one', { name: entry.name })}
      className={className}
      onClick={(event) => {
        extending.current = event.shiftKey
      }}
      onCheckedChange={() => {
        onSelect(entry, extending.current ? 'range' : 'toggle')
        extending.current = false
      }}
    />
  )
}

/** The press a file that is there hears: carried out, or onto the cover. */
function pressOf(entry: FileEntry, onPress: Props['onPress']) {
  if (onPress === undefined || entry.missing === true || isGhost(entry)) return undefined
  return (event: ReactPointerEvent) => onPress(entry, event)
}

/** A group gathered by a folder of the work's takes the files carried onto
 *  it (v0.202): its folder, `''` the top. */
function folderDrop(group: FileGroup): Record<string, string> {
  return group.by === 'place' && isFolder(group.key) ? { [FOLDER_DROP]: group.key } : {}
}

/** What a folder's group says while a file carried over it would move into
 *  it: a ring round the group, or a word beside the table's heading. Read
 *  apart from the list, so a carry redraws the mark and not every file. */
function FolderDropMark({ group, ring = false }: { group: FileGroup; ring?: boolean }) {
  const { t } = useTranslation()
  const { folder } = useCarry()
  if (group.by !== 'place' || folder !== group.key) return null
  const said = (
    <span className="rounded-xs bg-accent px-1.5 py-0.5 text-2xs font-medium text-on-accent normal-case">
      {t('files.carry.moveHere')}
    </span>
  )
  if (!ring) return said
  return (
    <span
      aria-hidden
      className="pointer-events-none absolute -inset-1.5 flex items-start justify-end rounded-md bg-accent-soft/40 p-1 ring-2 ring-accent"
    >
      {said}
    </span>
  )
}

/** The mark of a chosen file. */
const CHOSEN = 'bg-accent-soft ring-1 ring-accent ring-inset'

/** Whether a group of files gathered by place is a folder on disk - and its
 *  heading a path - rather than the space's copies or the rest. */
function isFolder(place: string): boolean {
  return !place.startsWith(':')
}

/**
 * The element a file is drawn as, with its menu on a right click when it has
 * one. The menu's trigger is the element itself, not a wrapper around it: a
 * box put between a table and its row is not a table any more.
 */
function Held({
  entry,
  menu,
  render,
  children,
}: {
  entry: FileEntry
  menu: Props['menu']
  render: ReactElement<Record<string, unknown>>
  children: ReactNode
}) {
  if (menu === undefined) return cloneElement(render, undefined, children)
  return (
    <RowContextMenu actions={menu(entry)} render={render}>
      {children}
    </RowContextMenu>
  )
}

/** The mark of the file that is playing. */
const PLAYING = 'ring-1 ring-accent ring-inset'

/**
 * A file as a tile: what it looks like, what it is called, and what can be
 * done with it - shown when the pointer is over the tile or the keyboard
 * reaches it, rather than standing on every picture of a board.
 *
 * The picture is shown whole rather than cropped to fill: a cover may be
 * square, a reference a tall screenshot, and a gallery that crops both to
 * one rectangle shows neither.
 */
function EntryTile({
  entry,
  large,
  onOpen,
  openLabel,
  actions,
  menu,
  playing,
  whereOf,
  onPress,
  selected,
  onSelect,
}: One & { large: boolean }) {
  const { t } = useTranslation()
  const where = whereOf?.(entry)
  const missing = entry.missing === true
  const ghost = isGhost(entry)
  const chosen = selected?.has(entry.key) === true
  // While any file is chosen every box stands, so the next is a press away.
  const choosing = (selected?.size ?? 0) > 0
  return (
    <Held
      entry={entry}
      menu={menu}
      render={
        <li
          className={cn(
            'group relative overflow-hidden ring-in rounded-md border bg-raise',
            missing || ghost ? 'border-dashed border-line-2' : 'border-line',
            playing === entry.path && PLAYING,
            chosen && CHOSEN,
          )}
        />
      }
    >
      {/* The card around it draws the edge and the corners, so the tile
          keeps neither; the focus ring is drawn inward to stay inside the
          card's clipping. */}
      <TileButton
        className={cn(
          'w-full items-center justify-center rounded-none border-0 bg-bg hover:bg-soft focus-visible:-outline-offset-2',
          large ? 'h-44' : 'h-26',
        )}
        title={openLabel(entry)}
        aria-label={openLabel(entry)}
        onClick={(event) => press(entry, event, onOpen, onSelect)}
        onPointerDown={
          onPress !== undefined && !missing && !ghost ? (event) => onPress(entry, event) : undefined
        }
      >
        {missing ? (
          // Its record names a file that is not there: what it was, greyed,
          // and the way to find it is the click.
          <span className="flex flex-col items-center gap-1.5 text-xs text-faint">
            <FileX aria-hidden className="size-7" />
            {t('files.missing.tile')}
          </span>
        ) : ghost ? (
          // Only in the cloud: the picture kept of it when its place was
          // freed, or the one its cloud keeps (v0.221), in grey - or its
          // kind. The click opens it, with the way back beside it.
          entry.preview !== undefined ? (
            <img
              src={thumbSrc(entry.preview, large ? 176 : 104)}
              alt={entry.name}
              className="pointer-events-none max-h-full max-w-full object-contain grayscale"
              draggable={false}
              loading="lazy"
              decoding="async"
            />
          ) : (
            <CloudKind entry={entry} />
          )
        ) : entry.category === 'audio' ? (
          // A sound has nothing to look at: the way to hear it, and its kind.
          <span className="flex flex-col items-center gap-1.5 font-mono text-xs tracking-caption text-faint uppercase">
            <Play aria-hidden className="size-8 rounded-full bg-accent p-2 text-on-accent" />
            {entry.ending}
          </span>
        ) : (
          <MediaPreview
            path={entry.path}
            alt={entry.name}
            across={large ? 176 : 104}
            className="pointer-events-none max-h-full max-w-full object-contain"
          />
        )}
      </TileButton>
      <p
        className={cn('flex items-center gap-1 px-2 py-1.5 text-xs', missing && 'text-faint')}
        title={where === undefined ? entry.name : `${entry.name}\n${where}`}
      >
        <span className={cn('truncate', missing && 'line-through')}>{entry.name}</span>
        {large && !missing && (
          <span className="ml-auto shrink-0 font-mono text-2xs text-faint">
            {formatBytes(entry.size)}
          </span>
        )}
      </p>
      <span className="absolute top-1.5 left-1.5 flex items-center gap-1">
        {onSelect !== undefined && (
          <span
            className={cn(
              'flex rounded-xs bg-raise/85 p-0.5 shadow-lift',
              !choosing && 'opacity-0 group-hover:opacity-100 focus-within:opacity-100',
            )}
          >
            <ChooseBox entry={entry} selected={selected} onSelect={onSelect} />
          </span>
        )}
        {entry.roles.map((role) => (
          <RoleBadge key={role} role={role} scene={entry.scene} />
        ))}
        <Places entry={entry} />
        <CloudBadge entry={entry} />
      </span>
      {actions !== undefined && (
        <span
          className={cn(
            'absolute top-1.5 right-1.5 flex gap-1',
            'opacity-0 group-hover:opacity-100 focus-within:opacity-100',
          )}
        >
          {actions(entry)}
        </span>
      )}
    </Held>
  )
}

/** A file only the cloud holds, drawn by its kind until its picture comes:
 *  the picture is asked for first while the tile is on the screen
 *  (v0.221). */
function CloudKind({ entry }: { entry: FileEntry }) {
  const shown = useRef<HTMLSpanElement>(null)
  const wants = mayHavePicture(entry)
  useEffect(() => {
    const element = shown.current
    if (!wants || element === null) return
    return watchForPicture(element, entry.path)
  }, [wants, entry.path])
  return (
    <span
      ref={shown}
      className="flex flex-col items-center gap-1.5 font-mono text-xs tracking-caption text-faint uppercase"
    >
      <Cloud aria-hidden className="size-7" />
      {entry.ending}
    </span>
  )
}

/** A file as a line of a list: its kind, its name, what it is, where it
 *  lies, its size. */
function EntryRow({
  entry,
  onOpen,
  openLabel,
  actions,
  menu,
  playing,
  whereOf,
  selected,
  onSelect,
  onPress,
}: One) {
  const Icon = entry.missing === true ? FileX : CATEGORY_ICON[entry.category]
  const choosing = (selected?.size ?? 0) > 0
  return (
    <Held
      entry={entry}
      menu={menu}
      render={
        <li
          className={cn(
            'group flex min-w-0 items-center gap-2 rounded-md px-1.5 py-0.5 hover:bg-soft',
            playing === entry.path && PLAYING,
            selected?.has(entry.key) === true && CHOSEN,
          )}
        />
      }
    >
      {onSelect === undefined ? (
        <Icon aria-hidden className="size-3.5 shrink-0 text-faint" />
      ) : (
        // The box stands where the kind is drawn, and takes its place while
        // the row is pointed at or anything is chosen: the row keeps its width.
        <span className="relative flex size-4 shrink-0 items-center justify-center">
          <Icon
            aria-hidden
            className={cn(
              'size-3.5 text-faint',
              choosing ? 'hidden' : 'group-hover:hidden group-focus-within:hidden',
            )}
          />
          <ChooseBox
            entry={entry}
            selected={selected}
            onSelect={onSelect}
            className={cn(!choosing && 'hidden group-hover:flex group-focus-within:flex')}
          />
        </span>
      )}
      <Button
        variant="link"
        className="min-w-0 justify-start truncate text-sm text-text"
        title={openLabel(entry)}
        onClick={(event) => press(entry, event, onOpen, onSelect)}
        onPointerDown={pressOf(entry, onPress)}
      >
        <span
          className={cn(
            'truncate',
            entry.missing === true && 'text-faint line-through',
            isGhost(entry) && 'text-dim',
          )}
        >
          {entry.name}
        </span>
      </Button>
      <Roles entry={entry} />
      <Places entry={entry} />
      <CloudBadge entry={entry} />
      <span className="ml-auto flex shrink-0 items-center gap-2">
        {whereOf !== undefined && (
          <span className="max-w-56 truncate text-xs text-faint" title={whereOf(entry)}>
            {whereOf(entry)}
          </span>
        )}
        {actions !== undefined && (
          <span className="flex gap-1 opacity-0 group-hover:opacity-100 focus-within:opacity-100">
            {actions(entry)}
          </span>
        )}
        <span className="w-16 text-right font-mono text-xs text-faint tabular-nums">
          {formatBytes(entry.size)}
        </span>
      </span>
    </Held>
  )
}

/** The table's columns a heading sorts by, and the sort each one is. */
const SORTED_BY: Record<string, SortBy> = {
  name: 'name',
  type: 'category',
  size: 'size',
  modified: 'modified',
}

/**
 * The files as one table: name, type, role, size, when it last changed - the
 * groups as rows across it, each heading the files under it. A heading
 * sorts every group by its column; pressed again, the other way round.
 */
function EntryTable({
  groups,
  headingOf,
  pathHeadings,
  sort,
  onSort,
  onOpen,
  openLabel,
  actions,
  menu,
  playing,
  whereOf,
  headingAction,
  selected,
  onSelect,
  onPress,
}: Pick<
  Props,
  | 'selected'
  | 'onSelect'
  | 'onPress'
  | 'groups'
  | 'headingOf'
  | 'pathHeadings'
  | 'sort'
  | 'onSort'
  | 'onOpen'
  | 'openLabel'
  | 'actions'
  | 'menu'
  | 'playing'
  | 'whereOf'
  | 'headingAction'
>) {
  const { t } = useTranslation()
  const columns = 5 + (actions === undefined ? 0 : 1) + (whereOf === undefined ? 0 : 1)
  const shown: Sort | undefined =
    sort === undefined
      ? undefined
      : {
          column:
            Object.keys(SORTED_BY).find((column) => SORTED_BY[column] === sort.sort) ?? 'name',
          direction: sort.descending ? 'desc' : 'asc',
        }
  const sortBy = (column: string) => {
    const by = SORTED_BY[column]
    if (by === undefined || onSort === undefined) return
    onSort({ sort: by, descending: sort?.sort === by ? !sort.descending : false })
  }
  const heading = (column: string, label: string, numeric = false) =>
    onSort === undefined ? (
      <TableHeader numeric={numeric}>{label}</TableHeader>
    ) : (
      <TableSortHeader column={column} sort={shown} onSortChange={sortBy} numeric={numeric}>
        {label}
      </TableSortHeader>
    )
  return (
    <Table className="table-fixed">
      <colgroup>
        <col />
        <col className="w-36" />
        {whereOf !== undefined && <col className="w-44" />}
        <col className="w-32" />
        <col className="w-24" />
        <col className="w-32" />
        {actions !== undefined && <col className="w-24" />}
      </colgroup>
      <TableHead>
        <TableRow>
          {heading('name', t('files.column.name'))}
          {heading('type', t('files.column.type'))}
          {whereOf !== undefined && <TableHeader>{t('files.column.where')}</TableHeader>}
          <TableHeader>{t('files.column.role')}</TableHeader>
          {heading('size', t('files.column.size'), true)}
          {heading('modified', t('files.column.modified'))}
          {actions !== undefined && (
            <TableHeader>
              <span className="sr-only">{t('files.column.actions')}</span>
            </TableHeader>
          )}
        </TableRow>
      </TableHead>
      {groups.map((group) => (
        <TableBody key={group.key} {...folderDrop(group)}>
          {/* The group's heading, as a row the width of the table: a
              heading of the rows under it, for a reader as for the eye. */}
          <TableRow>
            <th
              scope="rowgroup"
              colSpan={columns}
              className={cn(
                'caption px-3 pt-3 pb-1 text-left',
                pathHeadings &&
                  group.by === 'place' &&
                  isFolder(group.key) &&
                  'font-mono normal-case',
              )}
            >
              <span className="flex items-center gap-2">
                {headingOf(group)} · {group.entries.length}
                {headingAction?.(group)}
                <FolderDropMark group={group} />
              </span>
            </th>
          </TableRow>
          {group.entries.map((entry) => {
            const Icon = entry.missing === true ? FileX : CATEGORY_ICON[entry.category]
            return (
              <Held
                key={entry.key}
                entry={entry}
                menu={menu}
                render={
                  <TableRow
                    className={cn('group', selected?.has(entry.key) === true && CHOSEN)}
                    selected={playing === entry.path}
                  />
                }
              >
                <TableCell className="min-w-0">
                  <span className="flex min-w-0 items-center gap-2">
                    {onSelect === undefined ? (
                      <Icon aria-hidden className="size-3.5 shrink-0 text-faint" />
                    ) : (
                      <span className="relative flex size-4 shrink-0 items-center justify-center">
                        <Icon
                          aria-hidden
                          className={cn(
                            'size-3.5 text-faint',
                            (selected?.size ?? 0) > 0
                              ? 'hidden'
                              : 'group-hover:hidden group-focus-within:hidden',
                          )}
                        />
                        <ChooseBox
                          entry={entry}
                          selected={selected}
                          onSelect={onSelect}
                          className={cn(
                            (selected?.size ?? 0) === 0 &&
                              'hidden group-hover:flex group-focus-within:flex',
                          )}
                        />
                      </span>
                    )}
                    <Button
                      variant="link"
                      className="min-w-0 justify-start truncate text-sm text-text"
                      title={openLabel(entry)}
                      onClick={(event) => press(entry, event, onOpen, onSelect)}
                      onPointerDown={pressOf(entry, onPress)}
                    >
                      <span
                        className={cn(
                          'truncate',
                          entry.missing === true && 'text-faint line-through',
                          isGhost(entry) && 'text-dim',
                        )}
                      >
                        {entry.name}
                      </span>
                    </Button>
                    <Places entry={entry} />
                    <CloudBadge entry={entry} />
                  </span>
                </TableCell>
                <TableCell className="whitespace-nowrap text-dim">
                  {t(`files.category.${entry.category}`)}
                  {entry.ending !== '' && (
                    <span className="ml-1.5 font-mono text-xs text-faint uppercase">
                      {entry.ending}
                    </span>
                  )}
                </TableCell>
                {whereOf !== undefined && (
                  <TableCell className="truncate text-dim" title={whereOf(entry)}>
                    {whereOf(entry)}
                  </TableCell>
                )}
                <TableCell className="whitespace-nowrap">
                  <Roles entry={entry} />
                </TableCell>
                <TableCell numeric className="whitespace-nowrap text-dim">
                  {formatBytes(entry.size)}
                </TableCell>
                <TableCell className="whitespace-nowrap text-dim">
                  {entry.modified === undefined ? '' : formatMoment(entry.modified)}
                </TableCell>
                {actions !== undefined && (
                  <TableCell className="whitespace-nowrap">
                    <span className="flex justify-end gap-1 opacity-0 group-hover:opacity-100 focus-within:opacity-100">
                      {actions(entry)}
                    </span>
                  </TableCell>
                )}
              </Held>
            )
          })}
        </TableBody>
      ))}
    </Table>
  )
}

/** What a file is to its work, in words: for a line and a table's cell. */
function Roles({ entry }: { entry: FileEntry }) {
  if (entry.roles.length === 0) return null
  return (
    <span className="flex shrink-0 gap-1">
      {entry.roles.map((role) => (
        <RoleTag key={role} role={role} scene={entry.scene} />
      ))}
    </span>
  )
}

/** The words for a role: a still or a clip says the scene it is of. */
function useRoleWords() {
  const { t } = useTranslation()
  return (role: FileRole, scene: number | undefined) =>
    (role === 'frame' || role === 'clip') && scene !== undefined
      ? t(`files.role.${role}OfScene`, { scene })
      : t(`files.role.${role}`)
}

/** One role as a tag. The cover's is the accent's - it is what the work
 *  wears; the finished file's is the colour of something done. */
function RoleTag({ role, scene }: { role: FileRole; scene?: number }) {
  const words = useRoleWords()
  return (
    <span
      className={cn(
        'rounded-xs px-1.5 text-2xs font-semibold tracking-wide whitespace-nowrap',
        role === 'cover' && 'bg-accent text-on-accent',
        (role === 'candidate' || role === 'frame' || role === 'clip') && 'bg-soft text-dim',
        role === 'finished' && 'bg-good/15 text-good',
      )}
    >
      {words(role, scene)}
    </span>
  )
}

const ROLE_ICON: Record<FileRole, typeof File> = {
  cover: BookImage,
  candidate: Images,
  finished: CircleCheck,
  frame: Clapperboard,
  clip: Film,
}

/** One role as a mark on a tile (v0.189): an icon on the picture, its words
 *  for the pointer and a reader. On a picture, so it carries a ground of
 *  its own. */
function RoleBadge({ role, scene }: { role: FileRole; scene?: number }) {
  const words = useRoleWords()
  const Icon = ROLE_ICON[role]
  const said = words(role, scene)
  return (
    <span
      role="img"
      aria-label={said}
      title={said}
      className={cn(
        'flex h-5 items-center gap-0.5 rounded-sm px-1 shadow-lift',
        role === 'cover' ? 'bg-accent text-on-accent' : 'bg-raise/90',
        role === 'finished' && 'text-good',
        (role === 'candidate' || role === 'frame' || role === 'clip') && 'text-dim',
      )}
    >
      <Icon aria-hidden className="size-3.5" />
      {(role === 'frame' || role === 'clip') && scene !== undefined && (
        <span className="font-mono text-2xs">{scene}</span>
      )}
    </span>
  )
}

/** The other names of a hard-linked file (v0.189): one file, drawn once,
 *  that lies in more than one place of the work's folder. */
function Places({ entry }: { entry: FileEntry }) {
  const { t } = useTranslation()
  const others = entry.also ?? []
  if (others.length === 0) return null
  const count = others.length + 1
  const said = t('files.places', {
    count,
    places: [entry.relative ?? entry.name, ...others].join('\n'),
  })
  return (
    <span
      role="img"
      aria-label={said}
      title={said}
      className="flex h-5 shrink-0 items-center gap-0.5 rounded-sm bg-raise/90 px-1 text-2xs text-dim shadow-lift"
    >
      <Link2 aria-hidden className="size-3.5" />
      {t('files.placesShort', { count })}
    </span>
  )
}

/**
 * How a file stands with the space's cloud (v0.193), as a mark on it: on
 * its way up or back and how far, failed to go and why, up, changed since
 * it went, or only there. Nothing for a file the cloud has never held.
 */
function CloudBadge({ entry }: { entry: FileEntry }) {
  const { t } = useTranslation()
  const transfer = entry.transfer
  const mark = ((): { Icon: typeof File; said: string; tone: string; share?: number } | null => {
    if (transfer?.direction === 'move') {
      // The file is here and the cloud holds it; only its copy there is on
      // its way to the same steps (v0.257).
      if (transfer.state === 'failed') {
        return {
          Icon: CloudExclamationPoint,
          said: t('cloud.mark.failedMove', { reason: humanError(transfer.error) }),
          tone: 'text-bad',
        }
      }
      const running = transfer.state === 'running'
      return {
        Icon: CloudSync,
        said: running ? t('cloud.mark.goingMove') : t('cloud.mark.waitingMove'),
        tone: running ? 'text-accent' : 'text-dim',
      }
    }
    if (transfer !== undefined) {
      const up = transfer.direction === 'up'
      if (transfer.state === 'failed') {
        return {
          Icon: CloudExclamationPoint,
          said: t(up ? 'cloud.mark.failedUp' : 'cloud.mark.failedDown', {
            reason: humanError(transfer.error),
          }),
          tone: 'text-bad',
        }
      }
      const running = transfer.state === 'running'
      return {
        Icon: up ? CloudUpload : CloudDownload,
        said: running
          ? t(up ? 'cloud.mark.goingUp' : 'cloud.mark.comingDown')
          : t(up ? 'cloud.mark.waitingUp' : 'cloud.mark.waitingDown'),
        tone: running ? 'text-accent' : 'text-dim',
        share: running ? transfer.share : undefined,
      }
    }
    if (entry.cloud === 'up')
      return { Icon: CloudCheck, said: t('cloud.mark.up'), tone: 'text-good' }
    if (entry.cloud === 'changed') {
      return { Icon: CloudSync, said: t('cloud.mark.changed'), tone: 'text-warn' }
    }
    if (entry.cloud === 'onlyThere') {
      return { Icon: Cloud, said: t('cloud.mark.onlyThere'), tone: 'text-dim' }
    }
    return null
  })()
  if (mark === null) return null
  const { Icon, said, tone, share } = mark
  return (
    <span
      role="img"
      aria-label={said}
      title={said}
      className={cn(
        'flex h-5 shrink-0 items-center gap-0.5 rounded-sm bg-raise/90 px-1 shadow-lift',
        tone,
      )}
    >
      <Icon aria-hidden className="size-3.5" />
      {share !== undefined && (
        <span className="font-mono text-2xs tabular-nums">{Math.round(share * 100)}%</span>
      )}
    </span>
  )
}
