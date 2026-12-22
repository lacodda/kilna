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
 *
 * The work it was about is named (v0.232): after two presses of undo, "an edit
 * to a work" leaves a person looking for which one.
 */
export function sayUndone(taken: Undoable): string {
  const what = nameGesture(taken)
  return taken.also > 0 && !taken.whole
    ? i18n.t('undo.doneWith', { what, count: taken.also })
    : i18n.t('undo.done', { what })
}

/** What was taken back and is done again (v1.9.3), said the same way. */
export function sayRedone(done: Undoable): string {
  const what = nameGesture(done)
  return done.also > 0 && !done.whole
    ? i18n.t('undo.redoneWith', { what, count: done.also })
    : i18n.t('undo.redone', { what })
}

/** A gesture in words, with the work it was about when it had one - unless
 *  that is `here`, the work whose own screen says it. */
export function nameGesture(gesture: Undoable, here = ''): string {
  const what = whatOf(gesture)
  const name = aboutOf(gesture)
  return name === here || name === '' ? what : i18n.t('undo.about', { what, name })
}

/** A deletion says what went: a hand that let go of a stretch and of an idea
 *  reads two different lines (v1.9.1). */
function whatOf({ action, params }: Undoable): string {
  const entity = params.entity
  if (action !== 'undo.entity.discard' || typeof entity !== 'string') return i18n.t(action, params)
  return i18n.t('undo.deleted', {
    entity: i18n.t(`trash.entity.${entity}`).toLocaleLowerCase(i18n.language),
  })
}

/** The title of the work a gesture was about, or an empty string. */
export function aboutOf(gesture: Undoable | null): string {
  const name = gesture?.params.name
  return typeof name === 'string' ? name : ''
}
