import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { PlaylistItem, PlaylistView } from '@/lib/api/types'
import { notIn } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { Input } from '@/components/ui/input'
import { SkeletonList } from '@/components/ui/skeleton'
import { Dialog } from '@/components/AppDialog'
import { ReleaseFace, ReleaseFacts } from './ReleaseLine'

/** Which releases are offered: all, the ones out, the ones still to go, the
 *  ones no playlist by subject holds. */
const SHOWN = ['all', 'out', 'ahead', 'unsorted'] as const
type Shown = (typeof SHOWN)[number]

/**
 * Filling a playlist: the releases not in it yet, the latest first, found by
 * name and ticked - any number of them, put in as one gesture.
 */
export function AddReleasesDialog({
  playlist,
  onClose,
  onAdd,
}: {
  playlist: PlaylistView
  onClose: () => void
  onAdd: (releaseIds: string[]) => void
}) {
  const { t } = useTranslation()
  const releases = useQuery(queries.playlistReleases())
  const unsorted = useQuery(queries.unsortedReleases())
  const [text, setText] = useState('')
  const [shown, setShown] = useState<Shown>('all')
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set())

  const left = useMemo(() => notIn(playlist, releases.data ?? []), [playlist, releases.data])
  const loose = useMemo(
    () => new Set((unsorted.data ?? []).map((item) => item.release_id)),
    [unsorted.data],
  )
  const isShown = (item: PlaylistItem, which: Shown) =>
    which === 'all' ||
    (which === 'unsorted'
      ? loose.has(item.release_id)
      : (item.status === 'released') === (which === 'out'))
  const needle = text.trim().toLowerCase()
  const rows = left.filter(
    (item) => isShown(item, shown) && item.title.toLowerCase().includes(needle),
  )
  const { shown: drawn, sentinel } = useGrowingWindow(rows.length, `playlist-add:${playlist.id}`)

  const toggle = (id: string) => {
    const next = new Set(picked)
    if (!next.delete(id)) next.add(id)
    setPicked(next)
  }
  // What was ticked goes in the order the list has it, the oldest first: the
  // order a playlist put together by hand starts from.
  const chosen = left.filter((item) => picked.has(item.release_id)).reverse()

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      size="lg"
      title={t('playlists.addTo', { title: playlist.title })}
      dirty={picked.size > 0}
      footer={
        <Button
          variant="primary"
          disabled={chosen.length === 0}
          onClick={() => {
            onAdd(chosen.map((item) => item.release_id))
            onClose()
          }}
        >
          {chosen.length === 0
            ? t('playlists.addPicked')
            : t('playlists.addCount', { count: chosen.length })}
        </Button>
      }
    >
      <Input
        value={text}
        onChange={(event) => setText(event.target.value)}
        placeholder={t('playlists.findRelease')}
        aria-label={t('playlists.findRelease')}
      />
      <ChipGroup
        aria-label={t('playlists.which')}
        value={[shown]}
        onValueChange={(next) => setShown((next[0] as Shown | undefined) ?? 'all')}
      >
        {SHOWN.map((one) => (
          <Chip key={one} value={one} count={left.filter((item) => isShown(item, one)).length}>
            {t(`playlists.shown.${one}`)}
          </Chip>
        ))}
      </ChipGroup>
      {releases.isPending ? (
        <SkeletonList rows={6} />
      ) : rows.length === 0 ? (
        <EmptyState
          plain
          variant={left.length === 0 ? 'empty' : 'filtered'}
          title={left.length === 0 ? t('playlists.allIn') : t('playlists.noneFound')}
          className="p-2"
        />
      ) : (
        <ul className="flex flex-col gap-0.5">
          {rows.slice(0, drawn).map((item) => (
            <li key={item.release_id}>
              <Checkbox
                checked={picked.has(item.release_id)}
                onCheckedChange={() => toggle(item.release_id)}
                className="flex w-full min-w-0 items-center gap-2.5 rounded-md px-1.5 py-1 hover:bg-soft"
              >
                <ReleaseFace item={item} />
                <span className="min-w-0 flex-1 truncate">{item.title}</span>
                <ReleaseFacts item={item} />
              </Checkbox>
            </li>
          ))}
          {drawn < rows.length && <li ref={sentinel} aria-hidden className="h-8" />}
        </ul>
      )}
    </Dialog>
  )
}
