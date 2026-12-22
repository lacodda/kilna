import { Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  emptyOriginals,
  purgeOriginals,
  restoreOriginal,
  restoreOriginals,
} from '@/lib/api/pictures'
import {
  emptyTrash,
  purgeDeletion,
  purgeDeletions,
  restoreDeletion,
  restoreDeletions,
} from '@/lib/api/trash'
import type { TFunction } from 'i18next'
import type { DeletedEntity, Deletion, HeldOriginal, ProfileConfig } from '@/lib/api/types'
import { coverStyle } from '@/lib/cover'
import { clearDraftsFor } from '@/lib/drafts'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useCovers } from '@/lib/useCovers'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { useTicks } from '@/lib/useTicks'
import { say } from '@/lib/toast'
import { ActionBarButton } from '@/components/ui/action-bar'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Divider } from '@/components/ui/divider'
import { EmptyState } from '@/components/ui/empty-state'
import { SkeletonList } from '@/components/ui/skeleton'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { ConfirmAction } from '@/components/ConfirmAction'
import { Frame, Pane } from '@/components/ui/frame'
import { Loaded } from '@/components/Loaded'
import { RowMenu } from '@/components/RowMenu'
import { RowTick } from '@/components/RowTick'
import { SelectionBar } from '@/components/SelectionBar'
import { cn } from '@/lib/utils'
import { formatBytes, formatStamp } from '@/lib/format'
import { useEntryState, useKeptScroll } from '@/lib/trail'
import { useDebounced } from '@/lib/useDebounced'
import { useProfile } from '@/lib/useProfile'
import { deletionWords } from '@/lib/keysInWords'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'

/**
 * The word for what an entry used to be, one key per kind.
 *
 * A table rather than a key built from the kind: a kind added in the backend
 * showed as `trash.entity.cut` for as long as nobody noticed, because a key
 * spelled out at run time is invisible both to the compiler and to the locale
 * check. Written out, a new kind is a type error here until it has a word.
 */
const ENTITY_KEYS: Record<Kind, string> = {
  work: 'trash.entity.work',
  version: 'trash.entity.version',
  score: 'trash.entity.score',
  release: 'trash.entity.release',
  note: 'trash.entity.note',
  collection: 'trash.entity.collection',
  scene: 'trash.entity.scene',
  cut: 'trash.entity.cut',
  comment: 'trash.entity.comment',
  style: 'trash.entity.style',
  fact: 'trash.entity.fact',
  term: 'trash.entity.term',
  idea: 'trash.entity.idea',
  shelf: 'trash.entity.shelf',
  playlist: 'trash.entity.playlist',
  trial: 'trash.entity.trial',
  card: 'trash.entity.card',
  file: 'trash.entity.file',
  focusNote: 'trash.entity.focusNote',
  original: 'trash.entity.original',
}

/** What an entry is: a thing deleted, or the original of a picture written
 *  as WebP (v0.260) - a file of this machine the trash holds as well. */
type Kind = DeletedEntity | 'original'

function entityLabel(entity: Kind, t: (key: string) => string): string {
  return t(ENTITY_KEYS[entity])
}

/** One line of the trash, whichever it holds. */
interface Line {
  id: string
  kind: Kind
  /** The thing's own id: a work's, for the drafts that go with it. */
  entityId: string
  name: string
  origin: string | null
  workId: string | null
  at: string
  restorable: boolean
  /** What else is worth reading: an original's size, and its WebP's. */
  note?: string
}

function lineOfDeletion(entry: Deletion, config: ProfileConfig, t: TFunction): Line {
  return {
    id: entry.id,
    kind: entry.entity,
    entityId: entry.entity_id,
    name: nameOf(entry, config, t),
    origin: entry.origin,
    workId: entry.work_id,
    at: entry.deleted_at,
    restorable: entry.restorable,
  }
}

function lineOfOriginal(held: HeldOriginal, t: TFunction): Line {
  return {
    id: held.id,
    kind: 'original',
    entityId: held.id,
    name: held.name,
    origin: held.title,
    workId: held.work_id,
    at: held.converted_at,
    restorable: held.restorable,
    note: t('trash.heldFrom', {
      size: formatBytes(held.size),
      webp: formatBytes(held.webp_size),
    }),
  }
}

/*
 * What a kind chip is called in its group: "All" is a chip of its own, so
 * the kinds carry a prefix.
 */
const ALL_KINDS = 'all'
const chipOfKind = (kind: Kind | undefined) => (kind === undefined ? ALL_KINDS : `kind:${kind}`)
const kindOfChip = (chip: string | undefined) =>
  chip === undefined || chip === ALL_KINDS ? undefined : (chip.slice('kind:'.length) as Kind)

/**
 * What an entry is called: in the profile's words when the record names it
 * by keys - "Lyrics v13", "Short" - and as it was written otherwise (v0.198).
 * The label kept at deletion was made of the keys themselves.
 */
function nameOf(entry: Deletion, config: ProfileConfig, t: TFunction): string {
  return entry.name === undefined ? entry.label : deletionWords(entry.name, config, t)
}

/** Whether an entry is the one looked for: its name or what it came from. */
function matches(entry: Line, needle: string): boolean {
  if (needle === '') return true
  const said = `${entry.name} ${entry.origin ?? ''}`.toLocaleLowerCase()
  return said.includes(needle.toLocaleLowerCase())
}

function Row({
  entry,
  cover,
  ticked,
  onTick,
  onRestore,
  onPurge,
  busy,
}: {
  entry: Line
  /** The picture of the work it belongs to, when that work has one. */
  cover: string | undefined
  ticked: boolean
  onTick: (extend: boolean) => void
  onRestore: () => void
  onPurge: () => void
  busy: boolean
}) {
  const { t } = useTranslation()
  const name = entry.name

  return (
    <TableRow>
      <TableCell className="pr-0">
        <RowTick label={t('trash.select', { title: name })} checked={ticked} onToggle={onTick} />
      </TableCell>
      {/* The column that takes the rest of the width, and the one that
          truncates: `max-w-0` is what lets a table cell give up width to
          its neighbours at all. */}
      <TableCell className="w-full max-w-0">
        <span className="flex min-w-0 items-center gap-2">
          {/* The cover of the work it is or came from, so a version sits
              beside its song in the song's colour. What hangs off no work
              gets a plain square rather than a colour that belongs to
              nothing. */}
          <span
            aria-hidden
            className={cn(
              'size-5 shrink-0 rounded-sm border border-line/60',
              entry.workId === null && 'bg-soft',
              !entry.restorable && 'opacity-50',
            )}
            style={entry.workId === null ? undefined : coverStyle(entry.workId, cover)}
          />
          {/* The whole of it on hover, since a narrow window cuts it short. */}
          <span
            className="min-w-0 truncate"
            title={
              entry.origin === null ? name : `${name} ${t('trash.from', { origin: entry.origin })}`
            }
          >
            <span className={cn('font-semibold', !entry.restorable && 'text-dim')}>{name}</span>
            {entry.origin !== null && (
              <span className="ml-1 text-xs text-faint">
                {t('trash.from', { origin: entry.origin })}
              </span>
            )}
            {entry.note !== undefined && (
              <span className="ml-1 font-mono text-xs text-faint tabular-nums">{entry.note}</span>
            )}
          </span>
        </span>
      </TableCell>
      <TableCell className="whitespace-nowrap text-dim">{entityLabel(entry.kind, t)}</TableCell>
      <TableCell className="font-mono text-xs whitespace-nowrap text-dim tabular-nums">
        <time dateTime={entry.at} title={entry.at}>
          {formatStamp(entry.at)}
        </time>
      </TableCell>
      <TableCell>
        <div className="flex justify-end gap-1.5">
          <Button
            variant="ghost"
            size="xs"
            disabled={busy || !entry.restorable}
            // A version whose work is also in the trash cannot come back
            // alone. The button stays where the pointer and the Tab key
            // reach it, and says why - the tooltip on a disabled button was
            // dead until the set's Button learned to keep it.
            disabledReason={entry.restorable ? undefined : t('error.notRestorable')}
            onClick={onRestore}
          >
            {t('trash.restore')}
          </Button>
          {/* Behind a press of its own (v0.239): it stood seven pixels from
              Restore in every row, and it is the one act nothing takes back. */}
          <RowMenu
            label={t('trash.menu', { title: name })}
            actions={[
              {
                key: 'purge',
                icon: Trash2,
                label: t('trash.purge'),
                onSelect: onPurge,
                tone: 'danger',
              },
            ]}
          />
        </div>
      </TableCell>
    </TableRow>
  )
}

/**
 * What was thrown away, and the way back.
 *
 * Deleting anywhere in the app lands here, which is what lets the rest of the
 * app delete without asking first.
 */
export function TrashView() {
  const { t } = useTranslation()
  const { config } = useProfile()
  const kept = useKeptScroll('trash')
  const client = useQueryClient()
  const covers = useCovers(20)
  const [confirmingEmpty, setConfirmingEmpty] = useState(false)
  // The entry waiting on "delete for good?". Kept as the entry rather than an
  // id so the question can name it.
  const [purging, setPurging] = useState<Line | null>(null)

  const entries = useQuery(queries.deletions())
  // The originals of pictures written as WebP, held beside what was deleted
  // (v0.260): one trash, one way back.
  const originals = useQuery(queries.heldOriginals())
  const lines = useMemo(
    () =>
      [
        ...(entries.data ?? []).map((entry) => lineOfDeletion(entry, config, t)),
        ...(originals.data ?? []).map((held) => lineOfOriginal(held, t)),
      ].sort((a, b) => (a.at < b.at ? 1 : a.at > b.at ? -1 : 0)),
    [entries.data, originals.data, config, t],
  )
  // Found by name and narrowed by kind (v0.197): the owner's trash held 151
  // entries - works, notes, files, versions - in one table with neither, and
  // a work thrown away last month was a scroll through all of them. Kept on
  // the entry of the history, as every screen's filters.
  const [kind, setKind] = useEntryState<Kind | undefined>('trash.kind', undefined)
  const [text, setText] = useEntryState('trash.text', '')
  const needle = useDebounced(text.trim(), 150)
  // The kinds there are, the most held first, with how many of each.
  const kinds = useMemo(() => {
    const counted = new Map<Kind, number>()
    for (const entry of lines) {
      counted.set(entry.kind, (counted.get(entry.kind) ?? 0) + 1)
    }
    return [...counted].sort((a, b) => b[1] - a[1])
  }, [lines])
  const found = useMemo(
    () =>
      lines.filter(
        (entry) => (kind === undefined || entry.kind === kind) && matches(entry, needle),
      ),
    [lines, kind, needle],
  )
  const narrowed = kind !== undefined || needle !== ''
  // What is ticked, for the acts that take several at once (v0.239): three
  // works thrown away with one press came back one row at a time.
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set())
  const ticks = useTicks(
    found.map((entry) => entry.id),
    ticked,
    setTicked,
  )
  const [purgingMany, setPurgingMany] = useState(false)
  // Drawn a step at a time, as every long list is (v0.167).
  const { shown, sentinel } = useGrowingWindow(found.length, 'trash')

  // An original held is brought back and let go by commands of its own:
  // it is a file of this machine, not a thing of the space's log (v0.260).
  const isOriginal = (id: string) => lines.find((entry) => entry.id === id)?.kind === 'original'

  const restore = useAppMutation({
    mutationFn: (entry: Line) =>
      entry.kind === 'original' ? restoreOriginal(entry.id) : restoreDeletion(entry.id),
    failure: 'trash.restoreFailed',
    onSuccess: () => {
      // Restoring can put back anything - a work with its versions, scenes,
      // cuts, pictures and comments, a style with its references, a
      // membership - so every query is refreshed rather than a list of them
      // kept here. The list this replaced had already missed scenes, cuts,
      // comments and versions: a restored scene stayed invisible on its card
      // for up to half a minute. The trash is not a hot path; a stale screen
      // after a restore costs more than queries that did not need running.
      void client.invalidateQueries()
      say.ok(t('trash.restored'))
    },
  })

  const restoreMany = useAppMutation({
    mutationFn: async () => {
      const held = ticks.chosen.filter(isOriginal)
      const deleted = ticks.chosen.filter((id) => !isOriginal(id))
      const outcome =
        deleted.length === 0 ? { changed: 0, skipped: [] } : await restoreDeletions(deleted)
      if (held.length === 0) return outcome
      const brought = await restoreOriginals(held)
      return {
        changed: outcome.changed + brought.changed,
        skipped: [...outcome.skipped, ...brought.skipped],
      }
    },
    failure: 'trash.restoreFailed',
    onSuccess: (outcome) => {
      void client.invalidateQueries()
      ticks.clear()
      say.ok(t('trash.restoredMany', { count: outcome.changed }))
      say.skipped(
        outcome.skipped.map((one) => {
          const entry = lines.find((held) => held.id === one.id)
          return entry === undefined ? one : { ...one, title: entry.name }
        }),
      )
    },
  })

  // Purging and emptying are the only irreversible actions in the app, so they
  // are the only ones that still ask — there is no trash behind the trash.
  // Both ask through ConfirmAction: an alert a stray click cannot dismiss.
  const purge = useAppMutation({
    mutationFn: async (entry: Line) => {
      if (entry.kind === 'original') await purgeOriginals([entry.id])
      else await purgeDeletion(entry.id)
    },
    failure: 'trash.purgeFailed',
    refresh: [keys.deletions],
    onSuccess: (_result, entry) => {
      // Unsaved drafts are keyed by the work they belong to. Once the work is
      // gone for good nothing can ever reach them again, so they go with it.
      if (entry.kind === 'work') clearDraftsFor(entry.entityId)
      setPurging(null)
    },
  })

  const purgeMany = useAppMutation({
    mutationFn: async () => {
      const held = ticks.chosen.filter(isOriginal)
      const deleted = ticks.chosen.filter((id) => !isOriginal(id))
      const gone = deleted.length === 0 ? 0 : await purgeDeletions(deleted)
      return gone + (held.length === 0 ? 0 : await purgeOriginals(held))
    },
    failure: 'trash.purgeFailed',
    refresh: [keys.deletions],
    onSuccess: (count) => {
      for (const entry of lines) {
        if (entry.kind === 'work' && ticked.has(entry.id)) clearDraftsFor(entry.entityId)
      }
      setPurgingMany(false)
      ticks.clear()
      say.ok(t('trash.purgedMany', { count }))
    },
  })

  const empty = useAppMutation({
    mutationFn: async () => (await emptyTrash()) + (await emptyOriginals()),
    failure: 'trash.emptyFailed',
    refresh: [keys.deletions],
    onSuccess: (count) => {
      // Same reasoning as purge, for everything at once.
      for (const entry of lines) {
        if (entry.kind === 'work') clearDraftsFor(entry.entityId)
      }
      setConfirmingEmpty(false)
      say.ok(t('trash.emptied', { count }))
    },
  })

  const busy =
    restore.isPending ||
    restoreMany.isPending ||
    purge.isPending ||
    purgeMany.isPending ||
    empty.isPending
  const count = lines.length

  return (
    <Frame
      foot={
        ticks.chosen.length === 0 ? undefined : (
          <SelectionBar label={t('trash.bulk')} count={ticks.chosen.length} onClear={ticks.clear}>
            <ActionBarButton
              disabled={busy}
              render={<Button size="sm" variant="soft" />}
              onClick={() => restoreMany.mutate()}
            >
              {t('trash.restore')}
            </ActionBarButton>
            <Divider orientation="vertical" className="mx-1.5 h-5" />
            <ActionBarButton
              disabled={busy}
              render={<Button size="sm" variant="danger-ghost" />}
              onClick={() => setPurgingMany(true)}
            >
              {t('trash.purge')}
            </ActionBarButton>
          </SelectionBar>
        )
      }
      head={
        <>
          {kinds.length > 1 && (
            <ChipGroup
              aria-label={t('trash.kind')}
              value={[chipOfKind(kind)]}
              onValueChange={(next) => setKind(kindOfChip(next[0]))}
            >
              <Chip value={chipOfKind(undefined)} count={count}>
                {t('trash.allKinds')}
              </Chip>
              {kinds.map(([one, held]) => (
                <Chip key={one} value={chipOfKind(one)} count={held}>
                  {entityLabel(one, t)}
                </Chip>
              ))}
            </ChipGroup>
          )}
          {count > 0 && (
            <Input
              value={text}
              onChange={(event) => setText(event.target.value)}
              placeholder={t('trash.search')}
              aria-label={t('trash.search')}
              className="w-52"
            />
          )}
          <p className="text-sm text-faint">{t('trash.hint')}</p>
          <Button
            variant="danger-ghost"
            size="sm"
            className="ml-auto"
            disabled={busy || count === 0}
            disabledReason={
              entries.data !== undefined && count === 0 ? t('empty.trashTitle') : undefined
            }
            onClick={() => setConfirmingEmpty(true)}
          >
            {t('trash.empty')}
          </Button>
        </>
      }
    >
      <Loaded
        query={entries}
        fill
        skeleton={<SkeletonList rows={5} />}
        isEmpty={() => lines.length === 0}
        emptyState={
          <EmptyState
            title={t('empty.trashTitle')}
            body={t('empty.trashBody')}
            className="flex-1"
          />
        }
      >
        {() => (
          <Pane label={t('nav.trash')} viewportRef={kept}>
            {found.length === 0 && narrowed ? (
              <EmptyState
                variant="filtered"
                title={t('trash.noMatches')}
                action={
                  <Button
                    onClick={() => {
                      setKind(undefined)
                      setText('')
                    }}
                  >
                    {t('trash.showAll')}
                  </Button>
                }
              />
            ) : (
              <Table>
                {/* Sticky inside the pane's scroll: two hundred rows down, the
                  columns still say what they are. */}
                <TableHead sticky className="bg-raise">
                  <tr>
                    <TableHeader className="w-9 pr-0">
                      <Checkbox
                        checked={ticks.all}
                        indeterminate={ticks.chosen.length > 0 && !ticks.all}
                        onCheckedChange={ticks.toggleAll}
                        aria-label={t('trash.selectAll')}
                      />
                    </TableHeader>
                    <TableHeader className="caption font-semibold">{t('trash.what')}</TableHeader>
                    <TableHeader className="caption font-semibold">{t('trash.kind')}</TableHeader>
                    <TableHeader className="caption font-semibold">{t('trash.when')}</TableHeader>
                    <TableHeader />
                  </tr>
                </TableHead>
                <TableBody>
                  {found.slice(0, shown).map((entry) => (
                    <Row
                      key={entry.id}
                      entry={entry}
                      cover={entry.workId === null ? undefined : covers.get(entry.workId)}
                      busy={busy}
                      ticked={ticked.has(entry.id)}
                      onTick={(extend) => ticks.toggle(entry.id, extend)}
                      onRestore={() => restore.mutate(entry)}
                      onPurge={() => setPurging(entry)}
                    />
                  ))}
                  {shown < found.length && (
                    <tr ref={sentinel} aria-hidden>
                      <td colSpan={5} className="h-8" />
                    </tr>
                  )}
                </TableBody>
              </Table>
            )}
          </Pane>
        )}
      </Loaded>

      <ConfirmAction
        open={purging !== null}
        onOpenChange={(open) => {
          if (!open) setPurging(null)
        }}
        title={t('trash.purgeTitle', {
          label: purging === null ? '' : purging.name,
        })}
        description={t(
          purging?.kind === 'original' ? 'trash.purgeOriginalBody' : 'trash.purgeBody',
        )}
        actionLabel={t('trash.purge')}
        pending={purge.isPending}
        onConfirm={() => {
          if (purging !== null) purge.mutate(purging)
        }}
      />

      <ConfirmAction
        open={purgingMany}
        onOpenChange={setPurgingMany}
        title={t('trash.purgeManyTitle', { count: ticks.chosen.length })}
        description={t('trash.purgeManyBody')}
        actionLabel={t('trash.purge')}
        pending={purgeMany.isPending}
        onConfirm={() => purgeMany.mutate()}
      />

      <ConfirmAction
        open={confirmingEmpty}
        onOpenChange={setConfirmingEmpty}
        title={t('trash.emptyTitle')}
        description={t('trash.emptyBody', { count })}
        actionLabel={t('trash.empty')}
        pending={empty.isPending}
        onConfirm={() => empty.mutate()}
      />
    </Frame>
  )
}
