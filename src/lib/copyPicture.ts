import i18n from '@/i18n'
import { pictureCanvas } from '@/lib/pictureCanvas'
import { sightOf } from '@/lib/fileList'
import type { Shown } from '@/lib/shown'
import { say } from '@/lib/toast'

/** Whether a file can go to the clipboard as a picture: one the window draws
 *  and that is on this disk. */
export function copiesAsPicture(entry: Shown): boolean {
  return sightOf(entry) === 'image' && entry.missing !== true && entry.cloud !== 'onlyThere'
}

/** The picture as a PNG: the one kind every program reads from a clipboard. */
async function pngOf(path: string): Promise<Blob> {
  const canvas = await pictureCanvas(path)
  return new Promise((resolve, reject) => {
    canvas.toBlob((blob) => (blob === null ? reject(new Error(path)) : resolve(blob)), 'image/png')
  })
}

/**
 * Put a picture on the clipboard (v0.247), to be pasted into a generator's
 * page, a chat or an editor, and say how it went.
 *
 * The clipboard is handed the promise, not the bytes: it is asked while the
 * press is still the person's, and a picture of a few thousand pixels takes
 * longer to draw than a press lasts.
 */
export async function copyPicture(entry: Shown): Promise<void> {
  try {
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': pngOf(entry.path) })])
    say.ok(i18n.t('picture.copied'))
  } catch (cause) {
    say.failedTo(i18n.t('picture.copyFailed'), cause)
  }
}
