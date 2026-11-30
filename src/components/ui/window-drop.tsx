import { getCurrentWebview, type DragDropEvent } from '@tauri-apps/api/webview'
import type { DesktopDropEvent, DesktopDropSource } from './file-drop'

/*
 * Files dragged onto a Tauri window from the desktop, as a source FileDrop
 * listens to.
 *
 * With `dragDropEnabled` - Tauri's default on Windows - the window takes a
 * drop from a folder before the page does. No `drop` event reaches an
 * element; the webview reports it once, for the whole window, with the paths
 * and a position in physical pixels. kilna wrote that listener four times
 * over, each with its own conversion of the position and its own guard
 * against the listener that is still being taken down when the next one is
 * put up.
 *
 * So this is the one listener, shared: the first zone that subscribes starts
 * it, the last one to leave stops it, and every zone on the screen hears every
 * event and keeps the drop that lands on its own box. The position arrives in
 * the page's pixels - the physical ones divided by the window's
 * `devicePixelRatio`, which counts the page's zoom as well as the screen's
 * scale - so a zone compares it with `getBoundingClientRect()` and nothing
 * else.
 *
 * It is the only file of FileDrop's that imports Tauri. A product in a
 * browser does not install it, and outside Tauri - a browser preview, a test,
 * the stand - subscribing is a no-op rather than a throw on the first render.
 */

type Listener = (event: DesktopDropEvent) => void

const listeners = new Set<Listener>()

/** The webview listener now running, or none. A token rather than a flag:
 * an old listener whose `unlisten` has not resolved yet still delivers, and
 * it must not deliver a drop a second time beside the new one. */
let running: { stop: Promise<() => void> } | undefined

function start() {
  const self: { stop: Promise<() => void> } = { stop: Promise.resolve(() => {}) }
  running = self
  self.stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (running !== self) return
    const event = toPage(payload)
    for (const listener of [...listeners]) listener(event)
  })
  // A window that refused the listener (no permission for the event) leaves
  // the zones with the picker, which is what they had without it.
  self.stop.catch(() => {
    if (running === self) running = undefined
  })
}

function stopRunning() {
  const self = running
  running = undefined
  self?.stop.then((unlisten) => unlisten()).catch(() => undefined)
}

/** The webview's event in the page's own pixels. */
function toPage(payload: DragDropEvent): DesktopDropEvent {
  if (payload.type === 'leave') return { type: 'leave' }
  const ratio = window.devicePixelRatio
  const x = payload.position.x / ratio
  const y = payload.position.y / ratio
  if (payload.type === 'drop') return { type: 'drop', x, y, paths: payload.paths }
  return { type: payload.type, x, y }
}

/** The window's drops - the `source` of a FileDrop's `desktop` prop. */
export const windowDrop: DesktopDropSource = {
  subscribe(listener) {
    // The bridge is what `getCurrentWebview` reads its label from, so its
    // absence is the test - the same one WindowFrame makes.
    if (!('__TAURI_INTERNALS__' in window)) return () => {}
    listeners.add(listener)
    if (running === undefined) start()
    return () => {
      listeners.delete(listener)
      if (listeners.size === 0) stopRunning()
    }
  },
}
