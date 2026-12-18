import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { RefreshCw } from 'lucide-react'
import type { ScheduledRelease } from '@/lib/api/types'
import { publisherOf, publishersOf } from '@/lib/publishers'
import { queries } from '@/lib/query/queries'
import { useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { RefreshNumbers } from '@/features/releases/RefreshNumbers'

interface Props {
  release: ScheduledRelease
}

/**
 * A release's numbers read again by the plugin its door goes out through
 * (v0.227): shown for a release that is out with its link, when that
 * plugin reads numbers. Nothing shows otherwise - a release put out by hand
 * takes its numbers from the platform's export.
 */
export function RefreshReleaseNumbers({ release }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const plugins = useQuery(queries.plugins())
  const [open, setOpen] = useState(false)

  const executable = publisherOf(config, release)
  const publisher =
    executable === null || plugins.data === undefined
      ? undefined
      : publishersOf(config, plugins.data).find((one) => one.executable === executable)
  const linked = release.url != null && release.url.trim() !== ''
  if (
    publisher === undefined ||
    !publisher.offers.includes('numbers') ||
    release.status !== 'released' ||
    !linked
  ) {
    return null
  }

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" variant="ghost" onClick={() => setOpen(true)}>
        <RefreshCw aria-hidden />
        {t('publish.numbers.open', { service: publisher.service })}
      </Button>
      {open && (
        <RefreshNumbers
          publisher={publisher}
          release={{ id: release.id, title: release.work_title }}
          onClose={() => setOpen(false)}
        />
      )}
    </div>
  )
}
