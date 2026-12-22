import { useLocation, useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { openSpace, openTarget } from '@/lib/api/spaces'
import type { CurrentSpace } from '@/lib/api/types'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { enterSpace } from '@/lib/spaceStore'
import { say } from '@/lib/toast'
import { doorTo, JUMP, leaveSpace, takeUp } from '@/lib/trail'

/** What is true of the window rather than of a space: the day the calendar is
 *  on, and what stands beside it. */
const CARRIED = ['calendar.anchor', 'calendar.source', 'calendar.plans']

/**
 * Open another space in the window: the backend swaps its database, and
 * everything the window holds belongs to the space it left - so every cached
 * answer is dropped and asked again (ADR 0077).
 *
 * The window stays on its screen, the calendar on its month (v0.236): looking
 * at December in five channels was five times the dashboard, the calendar and
 * the arrows back to December.
 *
 * And each space as it was left (v0.245): the screen the window stays on is
 * the space's own last one of its kind - the note it was reading, the filter
 * it was narrowed by - rather than a fresh one.
 *
 * The screen's own list first, then the reset: a work left open would ask for
 * an id the new space does not have.
 */
function useArrive() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { key, pathname } = useLocation()
  const client = useQueryClient()
  return async (current: CurrentSpace, route: string | null = null) => {
    // From outside the window, or into another space: no place here to lead
    // back to.
    const screen = leaveSpace(key, pathname)
    enterSpace(current.space.id, CARRIED)
    takeUp()
    const door = route === null ? doorTo(screen, '') : { to: route }
    navigate(door.to, { state: { ...door.state, ...JUMP } })
    await client.resetQueries()
    say.ok(t('spaces.opened', { name: current.space.name }))
  }
}

/** Open a listed space by its id - on the screen the window is on, or at
 *  `route`: a space just made is begun on its dashboard. */
export function useOpenSpace(route: string | null = null) {
  const arrive = useArrive()
  return useAppMutation({
    mutationFn: openSpace,
    failure: 'spaces.openFailed',
    onSuccess: (current) => void arrive(current, route),
  })
}

/** Open a space at the screen a notice of it leads to (v1.11). */
export function useOpenSpaceAt() {
  const arrive = useArrive()
  return useAppMutation({
    mutationFn: ({ id }: { id: string; route: string }) => openSpace(id),
    failure: 'spaces.openFailed',
    onSuccess: (current, { route }) => void arrive(current, route),
  })
}

/** Open what a link or a double-clicked `space.kilna` names, and go where it
 *  points. */
export function useOpenTarget() {
  const arrive = useArrive()
  return useAppMutation({
    mutationFn: openTarget,
    failure: 'spaces.openFailed',
    onSuccess: (opened) => void arrive(opened.current, opened.route),
  })
}
