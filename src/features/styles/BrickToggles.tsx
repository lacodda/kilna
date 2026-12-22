import { useTranslation } from 'react-i18next'
import { Star } from 'lucide-react'
import type { StyleBrick } from '@/lib/api/types'
import { updateStyleBrick } from '@/lib/api/styles'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'

/** Star a style, or take its star off, from wherever it is shown. */
export function useStar() {
  return useAppMutation({
    mutationFn: ({ id, favorite }: { id: string; favorite: boolean }) =>
      updateStyleBrick(id, { favorite }),
    refresh: [keys.styles],
    failure: 'styles.saveFailed',
  })
}

/** The star that lifts a style in every picker. */
export function StarToggle({
  brick,
  tabIndex,
  className,
}: {
  brick: StyleBrick
  tabIndex?: number
  className?: string
}) {
  const { t } = useTranslation()
  const star = useStar()
  const starred = brick.favorite === true
  return (
    <Button
      variant="icon"
      size="icon-sm"
      tabIndex={tabIndex}
      aria-pressed={starred}
      aria-label={t('styles.favorite')}
      title={t('styles.favorite')}
      disabled={star.isPending}
      onClick={() => star.mutate({ id: brick.id, favorite: !starred })}
      className={className}
    >
      <Star aria-hidden className={starred ? 'fill-current text-warn' : undefined} />
    </Button>
  )
}

/**
 * The two things done to a style without opening it (v0.132, FR-05 5.2): a
 * star that lifts it in every picker, and a switch that takes it out of them
 * - `ready` and `dropped` - without losing what it says. A draft has nothing
 * to offer yet, so its switch waits for a description. `withSwitch` leaves
 * the switch out where the status is said beside it.
 */
export function BrickToggles({
  brick,
  withSwitch = true,
  className,
}: {
  brick: StyleBrick
  withSwitch?: boolean
  className?: string
}) {
  const { t } = useTranslation()
  const save = useAppMutation({
    mutationFn: (patch: { status: string }) => updateStyleBrick(brick.id, patch),
    refresh: [keys.styles],
    failure: 'styles.saveFailed',
  })

  return (
    <span className={cn('flex items-center gap-1.5', className)}>
      <StarToggle brick={brick} />
      {withSwitch && (
        // The switch takes no title of its own: the hint is said around it.
        <span
          className="flex"
          title={brick.status === 'draft' ? t('styles.enabledDraft') : t('styles.enabled')}
        >
          <Switch
            aria-label={t('styles.enabled')}
            checked={brick.status === 'ready'}
            disabled={brick.status === 'draft' || save.isPending}
            onCheckedChange={(on) => save.mutate({ status: on ? 'ready' : 'dropped' })}
          />
        </span>
      )}
    </span>
  )
}
