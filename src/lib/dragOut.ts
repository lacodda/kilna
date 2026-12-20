import type { MouseEvent, PointerEvent as ReactPointerEvent } from 'react'
import i18n from '@/i18n'
import { dragFilesOut } from '@/lib/api/folders'
import { pictureCanvas } from '@/lib/pictureCanvas'
import { say } from '@/lib/toast'

/*
 * Files carried out of the window to another program (v0.202, task 3209):
 * a folder of the system's file manager, an editor's timeline, a chat.
 *
 * The drag is the system's - the page cannot start one a desktop shell
 * lets out - so the window hands the paths to the backend, which starts it
 * while the button that began it is still down. While it lasts the window
 * hears its own files held over it as any drop: those are not taken in,
 * or a file let go on kilna by a slip of the hand would be attached to
 * the work it came from.
 */

/** The longest side of the picture drawn under the pointer. */
const SIDE = 96

/** How far the pointer moves before a press is a carry and not a click. */
export const DEADZONE = 6

/** How long the picture is waited for before the drag goes without it:
 *  the button is down, and a drag that starts late starts after it is up. */
const PATIENCE = 120

let out = false

/** Whether files of the window are on their way out of it now. */
export function isDraggingOut(): boolean {
  return out
}

/** A small PNG of a picture, for the drag; nothing for a file that is not
 *  one, or one the window does not draw in time. */
async function pictureOf(path: string | undefined): Promise<number[] | null> {
  if (path === undefined) return null
  const drawn = pictureCanvas(path, SIDE).then(
    (canvas) => {
      const bytes = atob(canvas.toDataURL('image/png').split(',')[1] ?? '')
      return Array.from(bytes, (one) => one.charCodeAt(0))
    },
    () => null,
  )
  const late = new Promise<null>((resolve) => setTimeout(() => resolve(null), PATIENCE))
  return Promise.race([drawn, late])
}

/**
 * Carry `paths` out of the window, drawn by the picture at `picture` when it
 * is one. Nothing happens while another carry out is under way.
 */
export async function dragOut(paths: readonly string[], picture?: string): Promise<void> {
  if (out || paths.length === 0) return
  out = true
  // A press let go while the picture was being drawn carries nothing: the
  // system's drag, begun with no button down, holds the window until the
  // mouse moves again, and lets the files go wherever it is then.
  let letGo = false
  const up = () => {
    letGo = true
  }
  window.addEventListener('pointerup', up)
  try {
    const drawn = await pictureOf(picture)
    if (!letGo) await dragFilesOut([...paths], drawn)
  } catch (cause) {
    say.failedTo(i18n.t('files.dragOutFailed'), cause)
  } finally {
    window.removeEventListener('pointerup', up)
    out = false
  }
}

let pressed = false

/**
 * Watch a press on a picture that has nowhere to go inside the window - a
 * reference of a style, a picture of a card: moved far enough, it goes out
 * with the system's drag at once, to a generator's page or a folder. A file
 * of a work, which can also be moved within kilna, is carried by `pressFile`
 * and goes out at the window's edge. Only the main button of a mouse or a pen.
 */
export function pressOut(event: ReactPointerEvent, path: string, picture: boolean): void {
  pressed = false
  if (event.button !== 0 || event.pointerType === 'touch') return
  const { clientX, clientY } = event

  function stop() {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', stop)
    window.removeEventListener('pointercancel', stop)
  }
  function move(moved: PointerEvent) {
    if (Math.hypot(moved.clientX - clientX, moved.clientY - clientY) < DEADZONE) return
    stop()
    pressed = true
    void dragOut([path], picture ? path : undefined)
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', stop)
  window.addEventListener('pointercancel', stop)
}

/** Whether a click ends a press that went out of the window: it opens
 *  nothing. A click with no press behind it - Enter, Space - always counts. */
export function endsCarryOut(event: MouseEvent): boolean {
  return pressed && event.detail > 0
}
