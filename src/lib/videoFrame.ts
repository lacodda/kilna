/*
 * A clip's frame as a picture (v0.202): the frame a clip is stopped at in
 * the viewer, drawn at its own size and handed over as bytes - the way a
 * cover is most often found, by stopping on the right moment of the take.
 */

import { formatSeconds } from '@/lib/timecode'

/** How finely a frame is kept: a cover is looked at large, and a frame of a
 *  clip has been through one encoder already. */
const QUALITY = 0.95

/** A frame, and the name it comes in under. */
export interface Frame {
  bytes: Uint8Array
  name: string
}

/**
 * The frame `video` shows now, at its own size, named after the clip and the
 * moment: `take-2-frame-1-23.jpg`. Null when the clip shows no picture yet.
 * The element must be read with `crossOrigin` set, or the window refuses to
 * hand over what it drew.
 */
export async function frameOf(video: HTMLVideoElement, clipName: string): Promise<Frame | null> {
  const { videoWidth: wide, videoHeight: tall } = video
  if (wide === 0 || tall === 0) return null
  const canvas = document.createElement('canvas')
  canvas.width = wide
  canvas.height = tall
  const context = canvas.getContext('2d')
  if (context === null) return null
  context.drawImage(video, 0, 0, wide, tall)
  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, 'image/jpeg', QUALITY),
  )
  if (blob === null) return null
  return {
    bytes: new Uint8Array(await blob.arrayBuffer()),
    name: frameName(clipName, video.currentTime),
  }
}

/** What a frame is called: the clip's name without its ending, and the
 *  moment, in the characters a file name may hold. */
export function frameName(clipName: string, seconds: number): string {
  const stem = clipName.replace(/\.[^.]+$/, '')
  const at = formatSeconds(Math.round(seconds * 10) / 10).replace(/[:.]/g, '-')
  return `${stem}-frame-${at === '' ? '0-00' : at}.jpg`
}
