import type { Endings } from '@/lib/api/types'
import { extensionOf, nameOf } from '@/lib/media'

/** What a file from disk is to a simple video, by its ending. */
export type Part = 'still' | 'loop' | 'track' | 'other'

export function partOf(path: string, endings: Endings): Part {
  const ending = extensionOf(path)
  if (endings.stills.includes(ending)) return 'still'
  if (endings.loops.includes(ending)) return 'loop'
  if (endings.tracks.includes(ending)) return 'track'
  return 'other'
}

/** Files dropped at once, sorted: the last picture and the last track
 *  among them, and the names of the rest, which a simple video cannot use. */
export function sortDropped(
  paths: readonly string[],
  endings: Endings,
): { picture: string | null; track: string | null; rest: string[] } {
  let picture: string | null = null
  let track: string | null = null
  const rest: string[] = []
  for (const path of paths) {
    const part = partOf(path, endings)
    if (part === 'still' || part === 'loop') picture = path
    else if (part === 'track') track = path
    else rest.push(nameOf(path))
  }
  return { picture, track, rest }
}

/** A file's name without its ending: what a video made from it is called. */
export function stemOf(path: string): string {
  const name = nameOf(path)
  const dot = name.lastIndexOf('.')
  return dot <= 0 ? name : name.slice(0, dot)
}

/** A path with `.mp4` on the end unless it ends in it already - what the
 *  plugin does to a name given without one, said before it is asked. */
export function asVideo(path: string): string {
  return extensionOf(path) === 'mp4' ? path : `${path}.mp4`
}
