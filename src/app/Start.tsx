import { useState } from 'react'
import { Navigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { openWorkId } from '@/lib/route'
import { placeLeft } from '@/lib/trail'
import { queries } from '@/lib/query/queries'
import { useProfile } from '@/lib/useProfile'
import { isThere } from '@/app/screens'
import { Splash } from '@/shell/Splash'

const HOME = <Navigate to="/dashboard" replace />

/**
 * Where the window opens (v0.245, ADR 0141): the screen kilna was closed on,
 * in this space, as it was left there - or the dashboard, when there is none
 * yet or it is there no more: a work deleted since, a screen the craft has
 * no longer.
 *
 * A work is asked for before it is gone to. Another screen's row that is
 * gone - a note, a term - leaves the screen with nothing open, which is what
 * it would say itself.
 */
export function Start() {
  const { config } = useProfile()
  // Read once: the window is keeping its place from the next screen on.
  const [left] = useState(placeLeft)
  const path = left?.to.split('?')[0] ?? ''
  const workId = openWorkId(path)
  const work = useQuery({ ...queries.work(workId ?? ''), enabled: workId !== undefined })

  if (left === undefined || !isThere(path, config)) return HOME
  if (workId !== undefined) {
    if (work.isPending) return <Splash />
    if (work.data == null) return HOME
  }
  return <Navigate to={left.to} replace state={left.state} />
}
