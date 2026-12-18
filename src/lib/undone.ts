import i18n from '@/i18n'
import type { Undoable } from '@/lib/api/types'

/**
 * What an undo took back, as the toast says it.
 *
 * One gesture is one undo (v0.114): keeping a package or making a clip from a
 * song records several operations, and they go back together. A gesture that
 * named itself is said by its name (v0.230) - "keeping the assistant's
 * proposal" says the whole of it. One that did not is said by the last of its
 * operations, with how many went with it, so "Taken back: adding a scene"
 * does not hide that the work and its two other scenes went too.
 */
export function sayUndone(taken: Undoable): string {
  const what = i18n.t(taken.action, taken.params)
  return taken.also > 0 && !taken.whole
    ? i18n.t('undo.doneWith', { what, count: taken.also })
    : i18n.t('undo.done', { what })
}
