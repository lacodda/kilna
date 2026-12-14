import type { MouseEvent } from 'react'
import { useLocation, useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { screenAt } from '@/app/screens'
import { queries } from '@/lib/query/queries'
import { openWorkId } from '@/lib/route'
import { wayBack } from '@/lib/trail'

/** The way back from the open entry, as a link draws it. */
export interface Back {
  /** What the place is called: a screen's name, or the title of a work. */
  label: string
  /** Its address, so the link says where it goes. */
  to: string
  /** Follows the link: a step back through the history where there is one. */
  onClick: (event: MouseEvent) => void
}

/**
 * Where "back" leads from the open entry, and what it is called (v0.194).
 *
 * The place it was opened from - the calendar, the dashboard, another work -
 * reached as a step back through the history rather than a new entry, so
 * the place is found as it was left and the history does not grow a loop.
 * A work opened by a jump, or from nowhere the trail knows, leads to the
 * catalogue, as a step forward: until v0.194 every work did.
 */
export function useWayBack(): Back {
  const { t } = useTranslation()
  const location = useLocation()
  const navigate = useNavigate()
  const way = wayBack(location.key)
  const to = way?.path ?? '/catalogue'
  const pathname = to.split('?')[0] ?? to
  const workId = openWorkId(pathname)
  const work = useQuery({ ...queries.work(workId ?? ''), enabled: workId !== undefined })

  return {
    // Nothing while another work's title loads, rather than a word replaced
    // a moment later. It was open a step ago, so it is rarely not at hand.
    label: workId === undefined ? t(screenAt(pathname).nav) : (work.data?.title ?? ''),
    to,
    onClick: (event) => {
      event.preventDefault()
      if (way === undefined) void navigate('/catalogue')
      else void navigate(-way.steps)
    },
  }
}
