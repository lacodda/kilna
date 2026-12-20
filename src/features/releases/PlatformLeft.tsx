import { useTranslation } from 'react-i18next'
import type { PlatformLeft as Left } from '@/lib/api/types'

/** What a plugin could not read on its platform, and why, in its own words:
 *  folded under how many, since most of the time there is nothing to do.
 *  `label` says it of a run that changed things there rather than read them. */
export function PlatformLeft({ left, label }: { left: readonly Left[]; label?: string }) {
  const { t } = useTranslation()
  if (left.length === 0) return null
  return (
    <details className="flex flex-col gap-1">
      <summary className="cursor-pointer text-dim">
        {label ?? t('publish.numbers.left', { count: left.length })}
      </summary>
      <ul className="mt-1 flex max-h-[30vh] flex-col gap-1 overflow-y-auto">
        {left.map((one, index) => (
          <li key={`${one.release ?? one.url ?? ''}-${index}`} className="text-xs">
            <b className="font-semibold text-text">{one.title}</b>
            <span className="text-dim">{` · ${one.why}`}</span>
          </li>
        ))}
      </ul>
    </details>
  )
}
