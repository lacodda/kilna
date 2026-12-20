import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { EyeOff, Pin, PinOff, Smartphone, type LucideIcon } from 'lucide-react'
import type { PlaylistView } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { openExternal } from '@/lib/link'
import type { PlaylistCheck } from '@/lib/playlistChecks'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'

/** The checks a playlist says aloud: an empty one shows that it is. */
type Told = Exclude<PlaylistCheck, { kind: 'empty' }>

const told = (checks: readonly PlaylistCheck[]): Told[] =>
  checks.filter((check): check is Told => check.kind !== 'empty')

function lookOf(check: Told): { icon: LucideIcon; ink: string } {
  switch (check.kind) {
    case 'closed':
      return { icon: EyeOff, ink: 'text-warn' }
    case 'short':
      return { icon: Smartphone, ink: 'text-warn' }
    case 'season':
      return check.phase === 'over'
        ? { icon: PinOff, ink: 'text-warn' }
        : { icon: Pin, ink: 'text-accent-2' }
  }
}

function sayCheck(check: Told, t: TFunction): string {
  switch (check.kind) {
    case 'closed':
      return t('playlists.checks.closed', { count: check.items.length, left: check.left })
    case 'short':
      return t('playlists.checks.short', { count: check.items.length })
    case 'season':
      return t(`playlists.checks.season.${check.phase}`, { day: formatDay(check.day) })
  }
}

/** What is to be put right about a playlist, a glyph each on its row. */
export function PlaylistMarks({ checks }: { checks: readonly PlaylistCheck[] }) {
  const { t } = useTranslation()
  return told(checks).map((check) => {
    const { icon: Icon, ink } = lookOf(check)
    const said = sayCheck(check, t)
    return (
      <span key={check.kind} title={said} className={cn('inline-flex shrink-0', ink)}>
        <Icon aria-hidden className="size-3.5" />
        <span className="sr-only">{said}</span>
      </span>
    )
  })
}

/**
 * The same over the releases of an open playlist, in words, each with what
 * settles it: the ones nobody can open and the shorts taken out together, the
 * platform's page opened for what only the platform can do.
 */
export function PlaylistChecks({
  playlist,
  checks,
  busy,
  onTakeOut,
}: {
  playlist: Pick<PlaylistView, 'url'>
  checks: readonly PlaylistCheck[]
  busy: boolean
  onTakeOut: (releaseIds: string[]) => void
}) {
  const { t } = useTranslation()
  const said = told(checks)
  if (said.length === 0) return null
  const { url } = playlist
  return (
    <ul
      aria-label={t('playlists.checks.title')}
      className="flex flex-col gap-1.5 rounded-md border border-line bg-soft px-3 py-2 text-sm"
    >
      {said.map((check) => {
        const { icon: Icon, ink } = lookOf(check)
        return (
          <li key={check.kind} className="flex min-w-0 items-center gap-2">
            <Icon aria-hidden className={cn('size-4 shrink-0', ink)} />
            <span className="min-w-0 flex-1">{sayCheck(check, t)}</span>
            {check.kind !== 'season' ? (
              <Button
                size="xs"
                disabled={busy}
                onClick={() => onTakeOut(check.items.map((item) => item.release_id))}
              >
                {t('playlists.checks.takeOut', { count: check.items.length })}
              </Button>
            ) : (
              url !== null && (
                <Button size="xs" onClick={() => void openExternal(url)}>
                  {t('playlists.checks.openPage')}
                </Button>
              )
            )}
          </li>
        )
      })}
    </ul>
  )
}
