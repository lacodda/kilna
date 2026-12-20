import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { openMedia } from '@/lib/api/folders'
import { say } from '@/lib/toast'

/** Open a file in the program the system opens it with. */
export function openOutside(path: string): void {
  openMedia(path).catch((cause: unknown) => say.failed(cause))
}

/** Show a file where it lies, in the file manager. */
export function reveal(path: string): void {
  revealItemInDir(path).catch((cause: unknown) => say.failed(cause))
}
