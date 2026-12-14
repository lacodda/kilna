import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'

/**
 * What a tool or a tab says when the plugin it runs on is missing or off,
 * with the way to it (v0.197): "Settings, Plugins" stood as plain words at
 * the end of the sentence, a place named and not reachable from where it was
 * named.
 */
export function PluginOff({ said, className }: { said: string; className?: string }) {
  const { t } = useTranslation()
  return (
    <p className={cn('flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-dim', className)}>
      <span>{said}</span>
      <Button
        variant="link"
        className="h-auto p-0 text-sm"
        render={<Link to="/settings/plugins" />}
      >
        {t('plugins.openSettings')}
      </Button>
    </p>
  )
}
