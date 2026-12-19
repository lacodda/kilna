import { mediaKindOf } from '@/lib/media'

/**
 * The sounds a paste carries, if it carries any: files copied in a folder, or
 * a take copied from a page. Told by the type the clipboard gives, and by the
 * ending where it gives none.
 */
export function soundsIn(event: ClipboardEvent): File[] {
  return Array.from(event.clipboardData?.files ?? []).filter(
    (file) => file.type.startsWith('audio/') || mediaKindOf(file.name) === 'sound',
  )
}
