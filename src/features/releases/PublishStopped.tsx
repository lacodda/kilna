import { useTranslation } from 'react-i18next'
import { Hand } from 'lucide-react'
import { Button } from '@/components/ui/button'

interface Props {
  /** What the plugin said, in its own words. */
  message: string
  service: string
  /** How many releases are left to go out by hand. */
  count: number
  onByHand: () => void
}

/**
 * A plugin stopped for a reason its releases can go round (v0.226, FR-22
 * 22.2 p.3): the platform's allowance is spent for now, or the space is not
 * signed in. What it said, and the way round: the walk by hand, with each
 * release's file, cover and fields to carry over - no allowance is spent on
 * a release put out by hand.
 */
export function PublishStopped({ message, service, count, onByHand }: Props) {
  const { t } = useTranslation()
  return (
    <div className="flex flex-col gap-2 text-sm">
      {message.trim() !== '' && <p className="text-warn">{message}</p>}
      <p className="text-dim">{t('publish.stopped', { service, count })}</p>
      <Button size="sm" className="self-start" onClick={onByHand}>
        <Hand aria-hidden />
        {t('publish.byHand', { count })}
      </Button>
    </div>
  )
}
