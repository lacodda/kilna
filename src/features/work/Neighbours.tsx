import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { useLocation, useNavigate } from 'react-router'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { neighboursOf } from '@/lib/trail'
import { useWayBack } from '@/shell/useWayBack'
import { Button } from '@/components/ui/button'

/**
 * The works either side of this one in the list it was opened out of
 * (v0.196): the calendar's releases in the order of their days, the
 * catalogue's rows as they were sorted and filtered, a collection's works, the
 * queue. Going through twenty songs to fix their covers was twenty trips back
 * to the list and twenty clicks on the next row.
 *
 * A step is made in place: the history keeps one entry for the walk, so
 * **Back** goes to the list, at the row of the work the walk stopped on. The
 * next work opens on the tab the walk is on. Nothing is drawn for a work come
 * to by the search, from another work, or from a list it is not in.
 */
export function Neighbours({ workId }: { workId: string }) {
  const { t } = useTranslation()
  const { key } = useLocation()
  const navigate = useNavigate()
  const back = useWayBack()
  const around = neighboursOf(key, workId)
  const previous = around?.previous
  const next = around?.next

  useEffect(() => {
    if (previous === undefined && next === undefined) return
    // A modifier and a key that types nothing, so it works from inside the
    // text as Alt+Left does. By the key's place, not its letter.
    const onKey = (event: KeyboardEvent) => {
      if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
      const to = event.code === 'PageUp' ? previous : event.code === 'PageDown' ? next : undefined
      if (to === undefined) return
      event.preventDefault()
      void navigate(`/works/${to}`, { replace: true })
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [previous, next, navigate])

  if (around === undefined) return null
  const go = (to: string | undefined) => {
    if (to !== undefined) void navigate(`/works/${to}`, { replace: true })
  }

  return (
    <div
      role="group"
      aria-label={t('card.neighbours.label', { place: back.label })}
      className="flex shrink-0 items-center gap-0.5"
    >
      <Button
        variant="icon"
        size="icon-sm"
        disabled={previous === undefined}
        onClick={() => go(previous)}
        aria-label={t('card.neighbours.previous')}
        title={t('card.neighbours.previousHint')}
      >
        <ChevronLeft aria-hidden />
      </Button>
      <span className="min-w-12 text-center font-mono text-xs text-dim tabular-nums">
        {t('card.neighbours.position', { position: around.position, total: around.total })}
      </span>
      <Button
        variant="icon"
        size="icon-sm"
        disabled={next === undefined}
        onClick={() => go(next)}
        aria-label={t('card.neighbours.next')}
        title={t('card.neighbours.nextHint')}
      >
        <ChevronRight aria-hidden />
      </Button>
    </div>
  )
}
