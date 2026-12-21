import { useTranslation } from 'react-i18next'
import type { Work } from '@/lib/api/types'
import { coverStyle } from '@/lib/cover'
import { shownPath } from '@/lib/shown'
import { useCoverPath } from '@/lib/useCovers'
import { cn } from '@/lib/utils'
import { Picture, Pictures } from '@/components/Pictures'
import { Invite, InviteLink, useLook, Widget } from '@/features/work/tabs/overview/Widget'

/**
 * The cover: the widget catalogue's picture. Until there is one, the colour
 * the work has had from its first day (`lib/cover`) stands in its place, and
 * the widget says so and offers the Files tab, where a cover is set. A cover
 * pressed opens large (v0.247); the widget around it still leads to the tab.
 */
export function CoverWidget({ work }: { work: Work }) {
  const { t } = useTranslation()
  const { presentation, size } = useLook()
  const cover = useCoverPath(work.id)
  const to = `/works/${work.id}/files`
  const missing = cover === undefined

  const box = cn(
    'shrink-0',
    presentation === 'card' ? (size === 'l' ? 'h-48 w-full' : 'h-24 w-full') : 'h-10 w-16',
  )
  const worn = cover === undefined ? undefined : shownPath(cover, work.title)

  const picture =
    worn === undefined ? (
      <div
        role="img"
        aria-label={t('files.cover')}
        className={cn('rounded-md', box)}
        style={coverStyle(work.id, undefined)}
      />
    ) : (
      <Pictures entries={[worn]}>
        <Picture of={worn} across={presentation === 'card' ? 480 : 64} className={box} />
      </Pictures>
    )

  return (
    <Widget
      caption={t('files.cover')}
      to={to}
      tone={missing ? 'empty' : 'plain'}
      actions={missing ? <InviteLink to={to}>{t('files.setCover')}</InviteLink> : undefined}
    >
      <div
        className={cn('flex min-w-0 gap-2', presentation === 'card' ? 'flex-col' : 'items-center')}
      >
        {picture}
        {missing && <Invite>{t('overview.coverMissing')}</Invite>}
      </div>
    </Widget>
  )
}
