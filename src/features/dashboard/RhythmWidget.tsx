import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import type { ScheduledRelease } from '@/lib/api/types'
import { rhythmMonths } from '@/lib/findings'
import { today } from '@/lib/month'
import { useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { Widget } from '@/features/dashboard/Widget'

/** This month and the next against the space's rhythm (v1.19): how many
 *  releases each holds of how many it is meant to. */
export function RhythmWidget({ slots }: { slots: readonly ScheduledRelease[] }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { config } = useProfile()
  const months = rhythmMonths(slots, config.rhythm, today())
  return (
    <Widget title={t('dashboard.rhythm')}>
      {months.length === 0 && <p className="text-sm text-faint">{t('dashboard.rhythmNone')}</p>}
      {months.map(({ first, title, booked, room }) => {
        const said = t('dashboard.rhythmHeld', { booked, count: room })
        return (
          <div key={first} className="flex min-w-0 flex-col gap-1">
            <p className="flex min-w-0 items-baseline gap-2 text-sm">
              <Button
                variant="link"
                onClick={() => void navigate('/calendar', { state: { day: first } })}
                className="min-w-0 flex-1 justify-start truncate text-text"
              >
                {title}
              </Button>
              <span className="shrink-0 text-xs text-dim">{said}</span>
            </p>
            <Progress
              value={room === 0 ? 100 : Math.min(100, Math.round((booked / room) * 100))}
              size="sm"
              label={`${title}: ${said}`}
            />
          </div>
        )
      })}
    </Widget>
  )
}
