import { useTranslation } from 'react-i18next'
import type { PlaylistItem } from '@/lib/api/types'
import { closingOf } from '@/lib/availability'
import { coverStyle } from '@/lib/cover'
import { formatDay } from '@/lib/format'
import { useCovers } from '@/lib/useCovers'
import { sayRelease, useProfile } from '@/lib/useProfile'
import { ClosedMark } from '@/components/ClosedMark'

/** The picture a release's work goes by, as a list of releases draws it. */
export function ReleaseFace({ item }: { item: PlaylistItem }) {
  const covers = useCovers(24)
  return (
    <span
      aria-hidden
      className="size-6 shrink-0 rounded-sm"
      style={coverStyle(item.work_id, covers.get(item.work_id))}
    />
  )
}

/** What a release is, the day it went out or is booked for, and who can still
 *  see it, at the end of its row. */
export function ReleaseFacts({ item }: { item: PlaylistItem }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const closing = closingOf(item)
  const day =
    item.day === null
      ? t('playlists.noDay')
      : item.status === 'released'
        ? formatDay(item.day)
        : t('playlists.bookedFor', { day: formatDay(item.day) })
  return (
    <>
      <span className="min-w-0 shrink truncate text-xs text-faint">
        {sayRelease(config, { work_kind: item.work_kind, kind: item.door })}
      </span>
      {closing !== null && <ClosedMark closing={closing} />}
      <span className="shrink-0 text-right text-xs text-dim tabular-nums">{day}</span>
    </>
  )
}
