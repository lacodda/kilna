import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import type { ScheduledRelease } from '@/lib/api/types'
import { missing, needKey, sayNeed } from '@/lib/readiness'
import { useProfile } from '@/lib/useProfile'
import { Checkbox } from '@/components/ui/checkbox'
import { NeedGlyph } from '@/components/NeedGlyph'

interface Props {
  release: Pick<ScheduledRelease, 'readiness' | 'work_kind' | 'kind'>
  checked: boolean
  disabled?: boolean
  onCheckedChange: (checked: boolean) => void
  /** What ticking it agrees to. */
  children: ReactNode
}

/**
 * What a release lacks of what its door asks for, and the tick that lets it
 * go without (v0.244). The words are the checklist's, so the gap read here is
 * the one the chip on the card counts; the tick is never remembered, because
 * it is about this release as it stands now.
 */
export function GoingWithout({ release, checked, disabled, onCheckedChange, children }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  return (
    <div className="flex flex-col gap-2 rounded-md border border-warn bg-warn-soft px-3 py-2 text-sm">
      <p className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="font-medium">{t('publish.lacks')}</span>
        {missing(release.readiness).map((need) => (
          <span key={needKey(need)} className="flex items-center gap-1">
            <NeedGlyph need={need} className="size-3.5 shrink-0 text-warn" />
            {sayNeed(need, config, release, t, 'name')}
          </span>
        ))}
      </p>
      <Checkbox checked={checked} disabled={disabled} onCheckedChange={onCheckedChange}>
        {children}
      </Checkbox>
    </div>
  )
}
