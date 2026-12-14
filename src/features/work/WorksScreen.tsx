import { Navigate, useLocation, useNavigate, useParams } from 'react-router'
import { wayBack } from '@/lib/trail'
import { WorkCard } from '@/features/work/WorkCard'

/**
 * An open work, filling the screen. The address carries which one and which
 * tab, so a tab can be linked to; a tab is changed in place, so the back
 * button leaves the work rather than walking its tabs (v0.194).
 *
 * Until v0.21 a list of every work sat beside it here, duplicating the
 * catalogue; `/works` with nothing open now sends you to the list that remains.
 */
export function WorksScreen() {
  const navigate = useNavigate()
  const location = useLocation()
  const { workId, tab } = useParams()

  if (workId === undefined) return <Navigate to="/catalogue" replace />

  return (
    <WorkCard
      key={workId}
      workId={workId}
      tab={tab}
      // A deleted work's card is left the way it was come to: back to the
      // place it was opened from, or the catalogue in its place.
      onDeleted={() => {
        const way = wayBack(location.key)
        if (way === undefined) void navigate('/catalogue', { replace: true })
        else void navigate(-way.steps)
      }}
      onUndone={(restored) => navigate(`/works/${restored}`)}
    />
  )
}
