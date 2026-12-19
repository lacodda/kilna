import { useTranslation } from 'react-i18next'
import { formatDay } from '@/lib/format'
import { Button } from '@/components/ui/button'
import {
  ConfirmDialog,
  ConfirmDialogActions,
  ConfirmDialogClose,
  ConfirmDialogDescription,
  ConfirmDialogHeader,
  ConfirmDialogPopup,
  ConfirmDialogTitle,
} from '@/components/ui/confirm-dialog'

interface Props {
  /** The day it was let go over, or nothing while the question is not asked. */
  date: string | null
  /** What was let go. */
  title: string
  /** Whether it can have gone out: a planned slot is no release. */
  release: boolean
  onOpenChange: (open: boolean) => void
  /** Put there as planned all the same. */
  onPlace: () => void
  /** Put there as already out: the day and the link are asked for next. */
  onOut: () => void
}

/**
 * Something let go over a day that has passed (v0.237).
 *
 * It was put there without a word, and turned overdue that moment - a finding
 * on the dashboard nobody had meant to make. There are two reasons to do it on
 * purpose, and they are the two buttons: it went out that day and is being
 * written down, or the plan is being kept as it was.
 */
export function PastDayDialog({ date, title, release, onOpenChange, onPlace, onOut }: Props) {
  const { t } = useTranslation()
  return (
    <ConfirmDialog open={date !== null} onOpenChange={onOpenChange}>
      <ConfirmDialogPopup size="md">
        <ConfirmDialogHeader>
          <ConfirmDialogTitle>
            {t('pastDay.title', { date: date === null ? '' : formatDay(date) })}
          </ConfirmDialogTitle>
          <ConfirmDialogDescription>
            {t(release ? 'pastDay.release' : 'pastDay.plan', { title })}
          </ConfirmDialogDescription>
        </ConfirmDialogHeader>
        <ConfirmDialogActions>
          <ConfirmDialogClose render={<Button />}>{t('dialog.cancel')}</ConfirmDialogClose>
          <Button onClick={onPlace}>{t('pastDay.place')}</Button>
          {release && (
            <Button variant="primary" onClick={onOut}>
              {t('pastDay.out')}
            </Button>
          )}
        </ConfirmDialogActions>
      </ConfirmDialogPopup>
    </ConfirmDialog>
  )
}
