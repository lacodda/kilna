import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Archive, ArchiveRestore, Plus, Trash2, X } from 'lucide-react'
import { moveInPlaylist } from '@/lib/api/playlists'
import type { PlaylistItem, PlaylistKind, PlaylistOrder, PlaylistView } from '@/lib/api/types'
import { moveTo } from '@/lib/collections'
import { announceEdited } from '@/lib/edited'
import { today } from '@/lib/month'
import { checksOf } from '@/lib/playlistChecks'
import { notIn, PLAYLIST_KINDS, PLAYLIST_ORDERS } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useKeptScroll, useListOrder } from '@/lib/trail'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { Pane } from '@/components/ui/frame'
import { InlineField } from '@/components/ui/inline-field'
import { ReorderGrip, ReorderIndicator, useReorder } from '@/components/ui/reorderable-list'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Select } from '@/components/AppSelect'
import { RowMenu } from '@/components/RowMenu'
import { AddReleasesDialog } from './AddReleasesDialog'
import { AgainstChannel } from './AgainstChannel'
import { PlaylistChecks } from './PlaylistChecks'
import { PlaylistFields } from './PlaylistFields'
import { ReleaseFace, ReleaseFacts } from './ReleaseLine'
import { usePlaylistGestures } from './usePlaylistGestures'

/**
 * An open playlist: what it is, and the releases in it in the order it is
 * read in.
 *
 * By default that is the order of the days they go out, which keeps itself.
 * Put in order by hand, a release is moved by its grip or by Alt with an
 * arrow, and the places stay whatever the order is switched to since.
 */
export function PlaylistDetail({
  playlist,
  onGone,
}: {
  playlist: PlaylistView
  onGone: () => void
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const client = useQueryClient()
  const kept = useKeptScroll('playlist')
  const { config } = useProfile()
  const { add, remove, edit, setAside, discard } = usePlaylistGestures()
  const [adding, setAdding] = useState(false)
  // What a playlist of everything lacks is said without being asked.
  const releases = useQuery({
    ...queries.playlistReleases(),
    enabled: playlist.kind === 'everything',
  })
  const lacking =
    playlist.kind === 'everything' ? notIn(playlist, releases.data ?? []).reverse() : []

  const byHand = playlist.ordering === 'hand'
  const stored = playlist.items.map((item) => item.release_id)
  // The order a drop asked for, until the answer brings it back; let go of
  // once the stored one has moved on, so an undo shows what it restored.
  const [asked, setAsked] = useState<{ from: string; order: string[] } | null>(null)
  const basis = stored.join(' ')
  if (asked !== null && asked.from !== basis) setAsked(null)
  const order = asked !== null && asked.from === basis ? asked.order : stored
  const byId = new Map(playlist.items.map((item) => [item.release_id, item]))
  const items = order.flatMap((id) => byId.get(id) ?? [])
  // A work opened from the list walks the playlist in its order.
  useListOrder(
    'playlist',
    items.map((item) => item.work_id),
  )

  const place = useAppMutation({
    mutationFn: ({ id, to }: { id: string; to: number }) => moveInPlaylist(playlist.id, id, to),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
    onSuccess: () =>
      announceEdited({ client, message: t('playlists.reordered'), refresh: refresh.playlist }),
  })
  const reorder = useReorder({
    order,
    onMove: (id, to) => {
      setAsked({ from: basis, order: moveTo(order, id, to) })
      place.mutate({ id, to }, { onError: () => setAsked(null) })
    },
    disabled: !byHand || place.isPending,
  })

  // Drawn a step at a time, except in the order by hand: where a row lands is
  // worked out from every row's place on the screen.
  const { shown: drawn, sentinel } = useGrowingWindow(items.length, `playlist:${playlist.id}`)
  const shown = byHand ? items.length : drawn

  return (
    <Pane
      label={playlist.title}
      viewportRef={kept}
      bodyClassName="flex flex-col gap-4 p-3"
      head={
        <>
          <InlineField
            label={t('playlists.name')}
            labelHidden
            value={playlist.title}
            onCommit={(title) => {
              const next = (title ?? '').trim()
              if (next === '') return false
              if (next !== playlist.title)
                return edit.mutateAsync({ id: playlist.id, patch: { title: next } }).then(() => {})
            }}
            className="min-w-0 flex-1 [&_input]:text-base [&_input]:font-semibold"
          />
          {playlist.aside && <Chip variant="soft">{t('playlists.aside')}</Chip>}
          <Select
            aria-label={t('playlists.kind')}
            value={playlist.kind}
            onChange={(kind) => {
              if (kind !== '' && kind !== playlist.kind)
                edit.mutate({ id: playlist.id, patch: { kind: kind as PlaylistKind } })
            }}
            options={PLAYLIST_KINDS.map((one) => ({
              value: one,
              label: t(`playlists.kinds.${one}`),
            }))}
            className="w-44"
          />
          <RowMenu
            label={playlist.title}
            actions={[
              {
                key: 'aside',
                icon: playlist.aside ? ArchiveRestore : Archive,
                label: t(playlist.aside ? 'playlists.keepAgain' : 'playlists.setAside'),
                onSelect: () => setAside(playlist, !playlist.aside),
              },
              {
                key: 'delete',
                icon: Trash2,
                label: t('playlists.delete'),
                tone: 'danger',
                onSelect: () => discard.mutate(playlist, { onSuccess: onGone }),
              },
            ]}
          />
        </>
      }
      foot={
        <>
          <Button size="sm" onClick={() => setAdding(true)} disabled={add.isPending}>
            <Plus aria-hidden />
            {t('playlists.addReleases')}
          </Button>
          {lacking.length > 0 && (
            <Button
              size="sm"
              variant="ghost"
              disabled={add.isPending}
              onClick={() =>
                add.mutate({ playlist, releaseIds: lacking.map((item) => item.release_id) })
              }
            >
              {t('playlists.addLacking', { count: lacking.length })}
            </Button>
          )}
          <span className="ml-auto font-mono text-xs text-faint">
            {t('playlists.held', { count: items.length })}
          </span>
        </>
      }
    >
      <PlaylistFields
        // A new one's boxes are its own: nothing typed is carried over.
        key={playlist.id}
        playlist={playlist}
        onEdit={(patch) => edit.mutateAsync({ id: playlist.id, patch })}
      />
      <PlaylistChecks
        playlist={playlist}
        checks={checksOf(playlist, config, today())}
        busy={remove.isPending}
        onTakeOut={(releaseIds) => remove.mutate({ playlist, releaseIds })}
      />
      <AgainstChannel playlistId={playlist.id} />
      <section className="flex flex-col gap-1.5">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="caption">{t('playlists.releases')}</h2>
          <SegmentedControl
            aria-label={t('playlists.ordering')}
            value={playlist.ordering}
            onValueChange={(next) => {
              if (next !== playlist.ordering)
                edit.mutate({ id: playlist.id, patch: { ordering: next as PlaylistOrder } })
            }}
            className="ml-auto"
          >
            {PLAYLIST_ORDERS.map((one) => (
              <Segment key={one} value={one}>
                {t(`playlists.orders.${one}`)}
              </Segment>
            ))}
          </SegmentedControl>
        </div>
        {items.length === 0 ? (
          <EmptyState
            plain
            title={t('playlists.emptyTitle')}
            body={t('playlists.emptyBody')}
            className="p-2"
          />
        ) : (
          <div {...reorder.listProps} data-list="playlist" className="relative">
            <ol className="flex flex-col gap-0.5">
              {items.slice(0, shown).map((item, index) => (
                <Row
                  key={item.release_id}
                  item={item}
                  index={index}
                  grip={byHand && items.length > 1 ? reorder.gripProps(item.release_id) : null}
                  rowProps={reorder.rowProps(item.release_id)}
                  dragging={reorder.dragging === item.release_id}
                  busy={remove.isPending}
                  onOpen={() => void navigate(`/works/${item.work_id}`)}
                  onRemove={() => remove.mutate({ playlist, releaseIds: [item.release_id] })}
                />
              ))}
              {shown < items.length && <li ref={sentinel} aria-hidden className="h-8" />}
            </ol>
            <ReorderIndicator offset={reorder.slotOffset} />
          </div>
        )}
      </section>
      {adding && (
        <AddReleasesDialog
          playlist={playlist}
          onClose={() => setAdding(false)}
          onAdd={(releaseIds) => add.mutate({ playlist, releaseIds })}
        />
      )}
    </Pane>
  )
}

/** One release where it stands: its place, its picture and name, what it is
 *  and when, and the way out of the playlist. */
function Row({
  item,
  index,
  grip,
  rowProps,
  dragging,
  busy,
  onOpen,
  onRemove,
}: {
  item: PlaylistItem
  index: number
  /** The grip's handlers; none where the days keep the order. */
  grip: ReturnType<ReturnType<typeof useReorder>['gripProps']> | null
  rowProps: ReturnType<ReturnType<typeof useReorder>['rowProps']>
  dragging: boolean
  busy: boolean
  onOpen: () => void
  onRemove: () => void
}) {
  const { t } = useTranslation()
  return (
    <li
      {...rowProps}
      data-goes={`/works/${item.work_id}`}
      tabIndex={0}
      aria-label={item.title}
      className={cn(
        'flex min-w-0 items-center gap-2 rounded-md px-1.5 py-1 text-sm hover:bg-soft focus-visible:outline-2 focus-visible:outline-accent',
        dragging && 'opacity-50',
      )}
    >
      {grip !== null && <ReorderGrip {...grip} title={t('playlists.move')} />}
      <span className="w-6 shrink-0 text-right font-mono text-xs text-faint tabular-nums">
        {index + 1}
      </span>
      <ReleaseFace item={item} />
      <Button
        variant="link"
        className="min-w-0 flex-1 justify-start truncate text-left text-sm text-text"
        onClick={onOpen}
      >
        {item.title}
      </Button>
      <ReleaseFacts item={item} />
      <Button
        variant="icon"
        size="icon-sm"
        title={t('playlists.takeOut')}
        aria-label={t('playlists.takeOutOne', { title: item.title })}
        disabled={busy}
        onClick={onRemove}
      >
        <X aria-hidden />
      </Button>
    </li>
  )
}
