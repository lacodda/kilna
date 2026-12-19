import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { X } from 'lucide-react'
import { ActionBar, ActionBarButton } from '@/components/ui/action-bar'
import { Button } from '@/components/ui/button'

interface Props {
  /** What the bar is called: "Bulk actions". */
  label: string
  /** How many rows are ticked. */
  count: number
  onClear: () => void
  /** Tick the rest of the list too, when some of it is not: a list without a
   *  box over it has no other way. */
  onAll?: { total: number; take: () => void }
  /** The acts, each an `ActionBarButton`. */
  children: ReactNode
}

/**
 * What can be done to the ticked rows of a list, while there are any.
 *
 * At the foot of the list, centred: a bar put in above a list moves every row
 * down by its height the moment the first box is ticked, and the second click
 * lands on the row below the one aimed at.
 *
 * A toolbar, so the whole bar is one stop on the Tab key and the arrows walk
 * its buttons.
 */
export function SelectionBar({ label, count, onClear, onAll, children }: Props) {
  const { t } = useTranslation()
  return (
    <ActionBar
      aria-label={label}
      className="mx-auto w-fit max-w-full flex-wrap gap-1.5 rounded-lg border border-line-2 bg-raise px-3 py-1.5 shadow-raise"
    >
      <span className="mr-1 text-sm font-semibold">{t('catalogue.chosen', { count })}</span>
      {children}
      {onAll !== undefined && count < onAll.total && (
        <ActionBarButton render={<Button size="sm" variant="ghost" />} onClick={onAll.take}>
          {t('catalogue.chooseAll', { count: onAll.total })}
        </ActionBarButton>
      )}
      <ActionBarButton
        render={<Button size="icon-sm" variant="icon" />}
        aria-label={t('catalogue.clearSelection')}
        title={t('catalogue.clearSelection')}
        onClick={onClear}
      >
        <X aria-hidden />
      </ActionBarButton>
    </ActionBar>
  )
}
