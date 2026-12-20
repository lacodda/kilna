import { fileSrc } from '@/lib/api/assets'
import { extensionOf } from '@/lib/media'

/** The longest side a drawing is given: an `svg` has no size of its own in
 *  pixels, and the window would draw it at the few its box says. */
const DRAWING = 2048

/**
 * The picture at `path` on a canvas, whole, or no longer than `longest` on its
 * longer side. Read through the asset protocol, which answers a request that
 * says where it comes from and only such a one - so the canvas can be read
 * back.
 */
export function pictureCanvas(path: string, longest?: number): Promise<HTMLCanvasElement> {
  return new Promise((resolve, reject) => {
    const image = new Image()
    image.crossOrigin = 'anonymous'
    image.onerror = () => reject(new Error(path))
    image.onload = () => {
      const side = Math.max(image.naturalWidth, image.naturalHeight, 1)
      const wanted = longest ?? (extensionOf(path) === 'svg' ? DRAWING : side)
      const scale = wanted / side
      const canvas = document.createElement('canvas')
      canvas.width = Math.max(1, Math.round(image.naturalWidth * scale))
      canvas.height = Math.max(1, Math.round(image.naturalHeight * scale))
      const pen = canvas.getContext('2d')
      if (pen === null) {
        reject(new Error(path))
        return
      }
      pen.drawImage(image, 0, 0, canvas.width, canvas.height)
      resolve(canvas)
    }
    image.src = fileSrc(path)
  })
}
