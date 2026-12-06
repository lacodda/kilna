import { describe, expect, it } from 'vitest'
import { asVideo, partOf, sortDropped, stemOf } from './files'

const ENDINGS = {
  stills: ['png', 'jpg'],
  loops: ['mp4', 'webm'],
  tracks: ['wav', 'mp3'],
}

// v0.176: files dropped on the Tools screen, taken by their endings as the
// backend lists them.
describe('files for a simple video', () => {
  it('tells a still, a loop and a track by the ending, whatever its case', () => {
    expect(partOf('C:/a/sky.PNG', ENDINGS)).toBe('still')
    expect(partOf('C:/a/waves.webm', ENDINGS)).toBe('loop')
    expect(partOf('C:/a/mix.wav', ENDINGS)).toBe('track')
    expect(partOf('C:/a/notes.txt', ENDINGS)).toBe('other')
  })

  it('takes the last picture and the last track dropped, and names the rest', () => {
    expect(
      sortDropped(['C:/a/one.png', 'C:/a/mix.mp3', 'C:/a/notes.txt', 'C:/a/waves.mp4'], ENDINGS),
    ).toEqual({ picture: 'C:/a/waves.mp4', track: 'C:/a/mix.mp3', rest: ['notes.txt'] })
  })

  it('names a video after its track and gives a name its ending', () => {
    expect(stemOf('C:\\music\\Night Drive.final.wav')).toBe('Night Drive.final')
    expect(asVideo('C:/out/Mix')).toBe('C:/out/Mix.mp4')
    expect(asVideo('C:/out/Mix.MP4')).toBe('C:/out/Mix.MP4')
  })
})
