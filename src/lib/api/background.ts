import { invoke } from '@tauri-apps/api/core'
import type { Background, BackgroundNews } from '@/lib/api/types'

// kilna with its window closed (v1.13, ADR 0170): whether it stays behind the
// tray, whether it starts with the system, and what it did meanwhile.

export const backgroundSettings = () => invoke<Background>('background_settings')
export const setBackgroundSettings = (wanted: Background) =>
  invoke<Background>('set_background_settings', { wanted })
/** Whether this space's pinned comments go up by themselves through a plugin. */
export const pinsByThemselves = (executable: string) =>
  invoke<boolean>('pins_by_themselves', { executable })
export const setPinsByThemselves = (executable: string, on: boolean) =>
  invoke<void>('set_pins_by_themselves', { executable, on })
/** What the background has for the window, handed over once. */
export const takeBackgroundNews = () => invoke<BackgroundNews[]>('take_background_news')
/** Show the window, now that there is something to see - unless kilna was
 *  started to stay behind the tray. */
export const showPainted = () => invoke<void>('show_painted')
/** Leave altogether, window and tray. */
export const quit = () => invoke<void>('quit')
