import type { TFunction } from 'i18next'
import { EyeOff, Link2, Trash2, type LucideIcon } from 'lucide-react'
import type { Release, ReleaseAvailability, ReleaseClosed } from '@/lib/api/types'
import { formatDay } from '@/lib/format'

// Who can still see what went out (v0.249, ADR 0144). That a release went out
// stays a fact; that its video was closed, left to those who have the link,
// or deleted since is said beside it.

/** The ways a release that is out is not open to everyone, in the order a
 *  person is offered them: from the widest to none. */
export const CLOSED: readonly ReleaseClosed[] = ['unlisted', 'private', 'deleted']

/** A release's standing as a choice holds it: open, or how it is closed. */
export type Standing = 'open' | ReleaseClosed

/** The glyph and the ink of each. One behind a link is still seen, so it is
 *  said quietly; one closed or gone is what a link to it runs into. */
export const CLOSED_LOOK: Record<ReleaseClosed, { icon: LucideIcon; ink: string }> = {
  unlisted: { icon: Link2, ink: 'text-info' },
  private: { icon: EyeOff, ink: 'text-warn' },
  deleted: { icon: Trash2, ink: 'text-bad' },
}

/** How closed a release is, or null: one open to everyone, and one that has
 *  not gone out. */
export function closingOf(
  release: Pick<Release, 'status' | 'availability'>,
): ReleaseAvailability | null {
  return release.status === 'released' ? release.availability : null
}

/** "Closed since 18 Dec · mixed anew": the whole of it in a line. */
export function sayClosing(closing: ReleaseAvailability, t: TFunction): string {
  const said = t(`availability.since.${closing.state}`, { date: formatDay(closing.since) })
  return closing.reason === undefined || closing.reason === ''
    ? said
    : `${said} · ${closing.reason}`
}
