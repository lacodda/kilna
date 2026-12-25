import type { VersionRole, VersionSummary } from '@/lib/api/types'

/**
 * What stands beside a text being read (v1.38): what was written about it, a
 * text of another role - a lyric beside the style prompt it is sung to - or
 * nothing. Which two roles are worth seeing together is the profile's to say.
 */

/** What was written about the text: a review, a critique (`lib/commentary`). */
export const COMMENTARY = 'commentary'
export const NOTHING = 'nothing'

/** The roles read beside `role`: those it names, and those that name it. */
export function rolesBeside(roles: readonly VersionRole[], role: string): VersionRole[] {
  const named = roles.find((one) => one.key === role)?.beside ?? []
  return roles.filter(
    (one) => one.key !== role && (named.includes(one.key) || (one.beside ?? []).includes(role)),
  )
}

/** The version a role is read by where none is asked for: its main one, the
 *  work's current one, or the newest. The list comes newest first. */
export function spokesmanOf(
  versions: readonly VersionSummary[],
  role: string,
): VersionSummary | null {
  const lane = versions.filter((version) => version.role === role)
  return (
    lane.find((version) => version.is_main) ??
    lane.find((version) => version.is_current) ??
    lane[0] ??
    null
  )
}
