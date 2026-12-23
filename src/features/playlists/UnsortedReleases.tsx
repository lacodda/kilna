import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { ListPlus } from 'lucide-react'
import type { PlaylistItem, UnsortedRelease } from '@/lib/api/types'
import { holding } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import { useListOrder } from '@/lib/trail'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { useTicks, type Ticks } from '@/lib/useTicks'
import { ActionBarButton } from '@/components/ui/action-bar'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { EmptyState } from '@/components/ui/empty-state'
import { Pane } from '@/components/ui/frame'
import { SkeletonList } from '@/components/ui/skeleton'
import { Loaded } from '@/components/Loaded'
import { RowTick } from '@/components/RowTick'
import { SelectionBar } from '@/components/SelectionBar'
import { PlaylistMenu } from './PlaylistMenu'
import { ReleaseFace, ReleaseFacts } from './ReleaseLine'
import { PlaylistChips } from './ReleasePlaylists'

/**
 * The releases left to sort (v0.252, ADR 0147): in no playlist by subject, or
 * in none - or several - of a topic each stands in one of (v1.24). The ones
 * out, which a viewer comes to by no list, and the ones with a day ahead,
 * which can be sorted before it.
 *
 * One put in a playlist here stays where it stood, with the playlist's name
 * on it, until the list is left: a release goes in two or three, and a row
 * gone at the first tick could not be given the second.
 */
export function UnsortedReleases() {
  const { t } = useTranslation()
  const unsorted = useQuery(queries.unsortedReleases())
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set())
  // What was left to sort when the list was opened; a release that has come
  // since stands first.
  const [first, setFirst] = useState<readonly PlaylistItem[] | null>(null)
  if (first === null && unsorted.data !== undefined && !unsorted.isFetching) {
    setFirst(unsorted.data)
  }
  const known = new Set((first ?? []).map((item) => item.release_id))
  const since = (unsorted.data ?? []).filter((item) => !known.has(item.release_id))
  const items = [...since, ...(first ?? [])]
  const out = items.filter((item) => item.status === 'released')
  const ahead = items.filter((item) => item.status !== 'released')
  const rows = [...out, ...ahead]

  const ticks = useTicks(
    rows.map((item) => item.release_id),
    ticked,
    setTicked,
  )
  useListOrder(
    'unsorted',
    rows.map((item) => item.work_id),
  )
  const { shown, sentinel } = useGrowingWindow(rows.length, 'unsorted')

  return (
    <Pane
      label={t('playlists.unsorted')}
      bodyClassName="p-3"
      head={
        <>
          <Checkbox
            checked={ticks.all}
            indeterminate={ticks.chosen.length > 0 && !ticks.all}
            disabled={rows.length === 0}
            onCheckedChange={ticks.toggleAll}
            aria-label={t('playlists.tickAll')}
          />
          <h2 className="shrink-0 text-base font-semibold">{t('playlists.unsorted')}</h2>
          <p className="min-w-0 truncate text-sm text-dim" title={t('playlists.unsortedHelp')}>
            {t('playlists.unsortedHelp')}
          </p>
        </>
      }
      foot={
        ticks.chosen.length === 0 ? undefined : (
          <SelectionBar
            label={t('playlists.sortTicked')}
            count={ticks.chosen.length}
            onClear={ticks.clear}
          >
            <PlaylistMenu
              releaseIds={ticks.chosen}
              trigger={<ActionBarButton render={<Button size="sm" variant="soft" />} />}
            >
              <ListPlus aria-hidden />
              {t('playlists.putIn')}
            </PlaylistMenu>
          </SelectionBar>
        )
      }
    >
      <Loaded
        query={unsorted}
        skeleton={<SkeletonList rows={8} />}
        isEmpty={() => rows.length === 0}
        emptyState={
          <EmptyState
            plain
            title={t('playlists.allSorted')}
            body={t('playlists.allSortedBody')}
            className="p-2"
          />
        }
        plain
      >
        {() => (
          <div className="flex flex-col gap-3">
            <Part name={t('playlists.shown.out')} items={out} upTo={shown} ticks={ticks} />
            <Part
              name={t('playlists.shown.ahead')}
              items={ahead}
              upTo={shown - out.length}
              ticks={ticks}
            />
            {shown < rows.length && <div ref={sentinel} aria-hidden className="h-8" />}
          </div>
        )}
      </Loaded>
    </Pane>
  )
}

/** Whether a topic asks something of a release. */
const asks = (left: UnsortedRelease | undefined) =>
  left !== undefined && (left.missing.length > 0 || left.twice.length > 0)

/** One half of the list, under its name and how many there are. */
function Part({
  name,
  items,
  upTo,
  ticks,
}: {
  name: string
  items: readonly PlaylistItem[]
  /** How many of them are drawn so far. */
  upTo: number
  ticks: Ticks
}) {
  if (items.length === 0 || upTo <= 0) return null
  return (
    <section className="flex flex-col gap-1">
      <h3 className="caption">
        {name} <span className="font-mono text-faint">{items.length}</span>
      </h3>
      <ul aria-label={name} className="flex flex-col gap-0.5">
        {items.slice(0, upTo).map((item) => (
          <Row
            key={item.release_id}
            item={item}
            ticked={ticks.chosen.includes(item.release_id)}
            onTick={(extend) => ticks.toggle(item.release_id, extend)}
          />
        ))}
      </ul>
    </section>
  )
}

/** One release: its tick, what it is and when, the playlists to put it in -
 *  and, once it is in some, which. */
function Row({
  item,
  ticked,
  onTick,
}: {
  item: PlaylistItem
  ticked: boolean
  onTick: (extend: boolean) => void
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const playlists = useQuery(queries.playlists())
  // What is left to say of it now; nothing once it is sorted.
  const left = useQuery(queries.unsortedReleases()).data?.find(
    (one) => one.release_id === item.release_id,
  )
  const stands = holding(playlists.data ?? [], item.release_id).length > 0
  return (
    <li
      data-goes={`/works/${item.work_id}`}
      className="flex min-w-0 flex-col gap-1 rounded-md px-1.5 py-1 text-sm hover:bg-soft"
    >
      <div className="flex min-w-0 items-center gap-2">
        <RowTick
          label={t('playlists.tickRelease', { title: item.title })}
          checked={ticked}
          onToggle={onTick}
        />
        <ReleaseFace item={item} />
        <Button
          variant="link"
          className="min-w-0 flex-1 justify-start truncate text-left text-sm text-text"
          onClick={() => void navigate(`/works/${item.work_id}`)}
        >
          {item.title}
        </Button>
        <ReleaseFacts item={item} />
        <PlaylistMenu
          releaseIds={[item.release_id]}
          trigger={
            <Button
              variant="icon"
              size="icon-sm"
              title={t('playlists.putIn')}
              aria-label={t('playlists.putInOne', { title: item.title })}
            />
          }
        >
          <ListPlus aria-hidden />
        </PlaylistMenu>
      </div>
      {(stands || asks(left)) && (
        <div className="flex flex-wrap items-center gap-1.5 pl-14">
          <PlaylistChips releaseId={item.release_id} />
          {left !== undefined && left.missing.length > 0 && (
            <span className="text-xs text-warn">
              {t('playlists.missing', { topics: left.missing.join(', ') })}
            </span>
          )}
          {left !== undefined && left.twice.length > 0 && (
            <span className="text-xs text-warn">
              {t('playlists.twice', { topics: left.twice.join(', ') })}
            </span>
          )}
        </div>
      )}
    </li>
  )
}
