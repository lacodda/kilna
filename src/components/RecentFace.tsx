import { coverStyle } from '@/lib/cover'
import { useCovers } from '@/lib/useCovers'
import { labelOf, useProfile } from '@/lib/useProfile'
import type { RecentWork } from '@/lib/useRecentWorks'

/** A work opened lately as it is recognised: its cover, its title, what kind
 *  of work it is where the craft has more than one. */
export function RecentFace({ work }: { work: RecentWork }) {
  return (
    <>
      <RecentCover work={work} />
      <RecentName work={work} />
    </>
  )
}

/** The cover alone: the icon of its line in a menu. */
export function RecentCover({ work }: { work: RecentWork }) {
  const covers = useCovers(32)
  return (
    <span
      aria-hidden
      className="size-8 shrink-0 rounded-sm"
      style={coverStyle(work.id, covers.get(work.id))}
    />
  )
}

/** The title and the kind. */
export function RecentName({ work }: { work: RecentWork }) {
  const { config } = useProfile()
  return (
    <span className="flex min-w-0 flex-1 flex-col text-left">
      <span className="truncate text-sm text-text" title={work.title}>
        {work.title}
      </span>
      {work.kind !== undefined && config.work_kinds.length > 1 && (
        <span className="truncate text-xs text-dim">{labelOf(config.work_kinds, work.kind)}</span>
      )}
    </span>
  )
}
