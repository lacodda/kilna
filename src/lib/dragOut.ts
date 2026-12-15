import i18n from '@/i18n'
import { fileSrc } from '@/lib/api/assets'
import { dragFilesOut } from '@/lib/api/folders'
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
  const drawn = new Promise<number[] | null>((resolve) => {
    const image = new Image()
    // Drawn on a canvas and read back: the asset protocol answers a
    // request that says where it comes from, and only such a one.
    image.crossOrigin = 'anonymous'
    image.onerror = () => resolve(null)
    image.onload = () => {
      try {
        const scale = SIDE / Math.max(image.naturalWidth, image.naturalHeight, 1)
        const canvas = document.createElement('canvas')
        canvas.width = Math.max(1, Math.round(image.naturalWidth * scale))
        canvas.height = Math.max(1, Math.round(image.naturalHeight * scale))
        canvas.getContext('2d')?.drawImage(image, 0, 0, canvas.width, canvas.height)
        const bytes = atob(canvas.toDataURL('image/png').split(',')[1] ?? '')
        resolve(Array.from(bytes, (one) => one.charCodeAt(0)))
      } catch {
        resolve(null)
      }
    }
    image.src = fileSrc(path)
  })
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
  try {
    await dragFilesOut([...paths], await pictureOf(picture))
  } catch (cause) {
    say.failedTo(i18n.t('files.dragOutFailed'), cause)
  } finally {
    out = false
  }
}
