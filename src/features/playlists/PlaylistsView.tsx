import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate, useParams } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import {
  Archive,
  ArchiveRestore,
  ArrowDown,
  ArrowLeftRight,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  Inbox,
  ListChecks,
  ListOrdered,
  Plus,
  Trash2,
} from 'lucide-react'
import type { PlaylistView } from '@/lib/api/types'
import { channelId, channelOf } from '@/lib/channelApart'
import { coverStyle } from '@/lib/cover'
import { UNSORTED } from '@/lib/playlistChecks'
import { byTopic, describePlaylist, matchesPlaylist, placeAmong } from '@/lib/playlists'
import { publishersOf } from '@/lib/publishers'
import { queries } from '@/lib/query/queries'
import { useEntryState, useKeptScroll } from '@/lib/trail'
import { useCovers } from '@/lib/useCovers'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Divider } from '@/components/ui/divider'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { Input } from '@/components/ui/input'
import { RowButton } from '@/components/ui/list-row'
import {
  ReorderGrip,
  ReorderIndicator,
  useReorder,
  type Reorder,
} from '@/components/ui/reorderable-list'
import { Skeleton, SkeletonList } from '@/components/ui/skeleton'
import { Loaded } from '@/components/Loaded'
import { RowMenu, type RowAction } from '@/components/RowMenu'
import { ChannelPlaylists } from './ChannelPlaylists'
import { NewPlaylistDialog } from './NewPlaylistDialog'
import { PlaylistMarks } from './PlaylistChecks'
import { PlaylistDetail } from './PlaylistDetail'
import { UnsortedReleases } from './UnsortedReleases'
import { usePlaylistGestures } from './usePlaylistGestures'

/**
 * The playlists of the space (ADR 0146): what a channel gathers its releases
 * into, under their topics in the owner's order, the open one beside them.
 *
 * One set aside - a playlist the channel has outgrown - keeps what it held
 * and waits folded under the rest: it is offered to no release any more, and
 * nothing it said is lost.
 */
export function PlaylistsView() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { playlistId } = useParams()
  const keptScroll = useKeptScroll('playlists')
  const playlists = useQuery(queries.playlists())
  const unsorted = useQuery(queries.unsortedReleases())
  const { config } = useProfile()
  const plugins = useQuery(queries.plugins())
  const channels = useQuery(queries.channelPlaylists())
  const [text, setText] = useEntryState('playlists.text', '')
  const [asideOpen, setAsideOpen] = useEntryState('playlists.aside', false)
  const [making, setMaking] = useState(false)

  const all = playlists.data ?? []
  const selected = all.find((one) => one.id === playlistId)
  // What is left to sort has a row of its own over the playlists (v0.252),
  // while there is any, or while it is open.
  const sorting = playlistId === UNSORTED
  const left = unsorted.data?.length ?? 0
  // The channels these can be held against: a row each, whether it was read
  // yet or not (v0.253).
  const publishers = publishersOf(config, plugins.data ?? []).filter((one) =>
    one.offers.includes('playlists'),
  )
  const against = publishers.find((one) => one.executable === channelOf(playlistId))
  const searching = text.trim() !== ''
  const found = searching ? all.filter((one) => matchesPlaylist(one, text)) : all
  const kept = found.filter((one) => !one.aside)
  const aside = found.filter((one) => one.aside)
  // Open by itself while something in it is what is being looked at.
  const asideShown = asideOpen || searching || selected?.aside === true
  const open = (id: string | null) => void navigate(id === null ? '/playlists' : `/playlists/${id}`)

  const make = (
    <Button variant="primary" onClick={() => setMaking(true)}>
      <Plus aria-hidden />
      {t('playlists.new')}
    </Button>
  )

  return (
    <Frame
      head={
        <>
          <Input
            value={text}
            onChange={(event) => setText(event.target.value)}
            placeholder={t('playlists.search')}
            aria-label={t('playlists.search')}
            className="w-64"
          />
          <div className="ml-auto">{make}</div>
        </>
      }
    >
      <ListDetail
        open={selected !== undefined || sorting || against !== undefined}
        list={
          <Pane label={t('nav.playlists')} bodyClassName="p-1.5" viewportRef={keptScroll}>
            <Loaded
              query={playlists}
              skeleton={<SkeletonList rows={6} />}
              isEmpty={() => found.length === 0}
              emptyState={
                <EmptyState
                  plain
                  variant={searching ? 'filtered' : 'empty'}
                  title={searching ? t('playlists.noMatches') : t('playlists.none')}
                  className="p-2"
                />
              }
              plain
            >
              {() => (
                <div className="flex flex-col gap-0.5">
                  {(left > 0 || sorting) && !searching && (
                    <RowButton
                      selected={sorting}
                      title={t('playlists.unsortedHelp')}
                      onClick={() => open(UNSORTED)}
                      start={<Inbox aria-hidden className="size-4 text-dim" />}
                      end={<span className="tabular-nums">{left}</span>}
                    >
                      {t('playlists.unsorted')}
                    </RowButton>
                  )}
                  {!searching &&
                    publishers.map((publisher) => {
                      const id = channelId(publisher.executable)
                      const apart = channels.data?.find(
                        (one) => one.plugin === publisher.executable,
                      )?.apart.length
                      return (
                        <RowButton
                          key={id}
                          selected={playlistId === id}
                          title={t('playlists.channel.help', { service: publisher.service })}
                          onClick={() => open(id)}
                          start={<ArrowLeftRight aria-hidden className="size-4 text-dim" />}
                          end={
                            apart === undefined || apart === 0 ? undefined : (
                              <span className="tabular-nums">{apart}</span>
                            )
                          }
                        >
                          {t('playlists.channel.title', { service: publisher.service })}
                        </RowButton>
                      )
                    })}
                  {byTopic(kept).map((group, at) => (
                    <Topic
                      key={group.topic ?? ''}
                      // The first ones need no heading to say they have no
                      // topic: a list of none but them is one plain list.
                      topic={group.topic}
                      heading={group.topic ?? (at === 0 ? null : t('playlists.noTopic'))}
                      playlists={group.playlists}
                      all={kept.map((one) => one.id)}
                      still={searching}
                      openId={playlistId}
                      onOpen={open}
                    />
                  ))}
                  {aside.length > 0 && (
                    <>
                      <Button
                        variant="ghost"
                        size="sm"
                        className="mt-2 justify-start text-dim"
                        aria-expanded={asideShown}
                        onClick={() => setAsideOpen(!asideShown)}
                      >
                        {asideShown ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />}
                        {t('playlists.asideCount', { count: aside.length })}
                      </Button>
                      {asideShown && (
                        <Topic
                          heading={null}
                          playlists={aside}
                          all={aside.map((one) => one.id)}
                          still
                          openId={playlistId}
                          onOpen={open}
                        />
                      )}
                    </>
                  )}
                </div>
              )}
            </Loaded>
          </Pane>
        }
        detail={
          selected !== undefined ? (
            <PlaylistDetail key={selected.id} playlist={selected} onGone={() => open(null)} />
          ) : sorting ? (
            <UnsortedReleases />
          ) : against !== undefined ? (
            <ChannelPlaylists key={against.executable} publisher={against} />
          ) : playlistId !== undefined &&
            (playlists.isPending || playlists.isFetching || plugins.isPending) ? (
            // Waiting, not gone: one just made opens before the list that
            // holds it has come back.
            <Skeleton className="flex-1 rounded-lg" />
          ) : playlistId !== undefined ? (
            <EmptyState
              title={t('playlists.gone')}
              body={t('playlists.goneBody')}
              className="flex-1"
            />
          ) : (
            <EmptyState
              className="flex-1"
              title={all.length === 0 ? t('playlists.none') : t('playlists.pick')}
              body={all.length === 0 ? t('playlists.noneBody') : t('playlists.pickBody')}
              action={all.length === 0 ? make : undefined}
            />
          )
        }
      />
      <NewPlaylistDialog open={making} onOpenChange={setMaking} onMade={(made) => open(made.id)} />
    </Frame>
  )
}

interface TopicProps {
  /** The topic, when these are of one: what is said of it is said here. */
  topic?: string | null
  /** The topic's name, over its playlists. */
  heading: string | null
  playlists: PlaylistView[]
  /** Every playlist of the order these are a part of. */
  all: string[]
  /** Nothing is moved: what is drawn is not the whole of the order. */
  still: boolean
  openId: string | undefined
  onOpen: (id: string) => void
}

/** The playlists of one topic, put in order among themselves by their grips. */
function Topic({ topic = null, heading, playlists, all, still, openId, onOpen }: TopicProps) {
  const { t } = useTranslation()
  const { move, setAside, askOne, discard } = usePlaylistGestures()
  const [first] = playlists
  const one = first?.one_of_topic === true
  const ids = playlists.map((one) => one.id)
  const put = (id: string, to: number) => move.mutate({ id, index: placeAmong(all, ids, id, to) })
  const moves = !still && playlists.length > 1
  const reorder = useReorder({ order: ids, onMove: put, disabled: !moves || move.isPending })

  return (
    <>
      {heading !== null && (
        <div className="flex items-center gap-1">
          <Divider spacing="sm" label={heading} decorative className="min-w-0 flex-1" />
          {one && (
            <span className="shrink-0 text-xs text-dim" title={t('playlists.oneEachHelp')}>
              {t('playlists.oneEach')}
            </span>
          )}
          {topic !== null && first !== undefined && (
            <RowMenu
              label={t('playlists.topicMenu', { topic })}
              actions={[
                {
                  key: 'one',
                  icon: one ? ListOrdered : ListChecks,
                  label: t(one ? 'playlists.askAny' : 'playlists.askOne'),
                  onSelect: () => askOne(first, topic, !one),
                },
              ]}
            />
          )}
        </div>
      )}
      <div {...reorder.listProps} className="relative">
        <ul aria-label={heading ?? t('nav.playlists')} className="flex flex-col gap-0.5">
          {playlists.map((playlist, at) => {
            const actions: RowAction[] = []
            if (moves && at > 0) {
              actions.push({
                key: 'up',
                icon: ArrowUp,
                label: t('playlists.moveUp'),
                onSelect: () => put(playlist.id, at - 1),
              })
            }
            if (moves && at < playlists.length - 1) {
              actions.push({
                key: 'down',
                icon: ArrowDown,
                label: t('playlists.moveDown'),
                onSelect: () => put(playlist.id, at + 1),
              })
            }
            actions.push(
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
                onSelect: () => discard.mutate(playlist),
              },
            )
            return (
              <Row
                key={playlist.id}
                playlist={playlist}
                selected={playlist.id === openId}
                dragging={reorder.dragging === playlist.id}
                rowProps={reorder.rowProps(playlist.id)}
                grip={moves ? reorder.gripProps(playlist.id) : null}
                onOpen={() => onOpen(playlist.id)}
                actions={actions}
              />
            )
          })}
        </ul>
        <ReorderIndicator offset={reorder.slotOffset} />
      </div>
    </>
  )
}

/** One playlist: the picture of its first release, as the platform shows it,
 *  its name, what it is for, how many it holds. */
function Row({
  playlist,
  selected,
  dragging,
  rowProps,
  grip,
  onOpen,
  actions,
}: {
  playlist: PlaylistView
  selected: boolean
  dragging: boolean
  rowProps: ReturnType<Reorder<string>['rowProps']>
  grip: ReturnType<Reorder<string>['gripProps']> | null
  onOpen: () => void
  actions: RowAction[]
}) {
  const { t } = useTranslation()
  const covers = useCovers(24)
  const [first] = playlist.items
  // The open one is in sight: one just made stands last, and a release's card
  // opens any of them.
  const row = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (selected) row.current?.scrollIntoView({ block: 'nearest' })
  }, [selected])
  return (
    <li
      {...rowProps}
      className={cn('flex items-center gap-1 rounded-md', dragging && 'opacity-50')}
    >
      {grip !== null && <ReorderGrip {...grip} title={t('playlists.movePlaylist')} />}
      <div ref={row} className="min-w-0 flex-1">
        <RowButton
          selected={selected}
          title={playlist.title}
          onClick={onOpen}
          start={
            first === undefined ? (
              <span aria-hidden className="size-6 rounded-sm border border-dashed border-line-2" />
            ) : (
              <span
                aria-hidden
                className="size-6 rounded-sm"
                style={coverStyle(first.work_id, covers.get(first.work_id))}
              />
            )
          }
          description={describePlaylist(playlist, t)}
          end={
            <span className="flex items-center gap-1.5">
              <PlaylistMarks checks={playlist.checks} />
              <span className="tabular-nums">{playlist.items.length}</span>
            </span>
          }
        >
          {playlist.title}
        </RowButton>
      </div>
      <RowMenu label={t('playlists.menu', { title: playlist.title })} actions={actions} />
    </li>
  )
}
