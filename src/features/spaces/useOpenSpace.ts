import { useLocation, useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { openSpace, openTarget } from '@/lib/api/spaces'
import type { CurrentSpace } from '@/lib/api/types'
import { forgetFilters } from '@/lib/catalogue'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { forgetSession } from '@/lib/sessionStore'
import { say } from '@/lib/toast'
import { JUMP, leaveSpace } from '@/lib/trail'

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
    const same = leaveSpace(key, pathname)
    forgetSession(CARRIED)
    forgetFilters()
    navigate(route ?? same, { state: JUMP })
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
