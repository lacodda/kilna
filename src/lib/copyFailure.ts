import type { TFunction } from 'i18next'
import type { CopyFailure } from '@/components/ui/copy-button'
import { say } from '@/lib/toast'

/**
 * The toast for a copy button's failure, in words that say what to do.
 *
 * Until dowel-ui 1.1 a copy button said only that it had failed, and every
 * screen said "Could not copy that." whatever the reason. The two reasons
 * want different advice: a window with no clipboard will not get one by
 * pressing again, and a clipboard that refused - the window lost the focus,
 * another program held it - most often takes the next press.
 */
export function sayCopyFailed(t: TFunction, failure?: CopyFailure): void {
  say.warn(
    t('work.copyFailed'),
    failure?.reason === 'unavailable' ? t('work.copyNoClipboard') : t('work.copyAgain'),
  )
}

/** A copy button's `onCopy` that says a failure and nothing else. */
export function onCopyFailure(t: TFunction) {
  return (ok: boolean, failure?: CopyFailure) => {
    if (!ok) sayCopyFailed(t, failure)
  }
}
