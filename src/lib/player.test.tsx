import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, renderHook } from '@testing-library/react'
import {
  closePlayer,
  playTrack,
  seekTo,
  setVolume,
  soundThrough,
  togglePlaying,
  trackArrived,
  usePlaying,
  usePlayingTime,
  type Playing,
} from '@/lib/player'
import { mockBackend } from '@/test/backend'

const track = (name: string, away = false): Playing => ({
  path: `D:/s/${name}`,
  name,
  where: '',
  away,
  about: { workId: 'w', title: 'Harbour Lights', to: '/works/w' },
})

let element: HTMLAudioElement
let letGo: () => void
let paused = true

beforeEach(() => {
  paused = true
  mockBackend({})
  vi.spyOn(HTMLMediaElement.prototype, 'paused', 'get').mockImplementation(() => paused)
  vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => undefined)
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function (
    this: HTMLMediaElement,
  ) {
    paused = false
    this.dispatchEvent(new Event('play'))
    return Promise.resolve()
  })
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(function (
    this: HTMLMediaElement,
  ) {
    if (paused) return
    paused = true
    this.dispatchEvent(new Event('pause'))
  })
  element = document.body.appendChild(document.createElement('audio'))
  letGo = soundThrough(element)
})
afterEach(() => {
  letGo()
  element.remove()
  vi.restoreAllMocks()
})

const watch = () => renderHook(() => ({ ...usePlaying(), time: usePlayingTime() })).result

describe('the window player', () => {
  it('plays one thing at a time, and goes on with the one it has', () => {
    const now = watch()
    act(() => playTrack(track('a.wav')))
    expect(now.current).toMatchObject({ playing: true, track: { name: 'a.wav' } })
    act(() => seekTo(12))
    act(() => togglePlaying())
    expect(now.current.playing).toBe(false)
    // Asked for again, it goes on from where it stands.
    act(() => playTrack(track('a.wav')))
    expect(now.current).toMatchObject({ playing: true, time: 12 })
    act(() => playTrack(track('b.wav')))
    expect(now.current).toMatchObject({ playing: true, time: 0, track: { name: 'b.wav' } })
    act(() => closePlayer())
    expect(now.current).toMatchObject({ playing: false, track: null })
    expect(element.getAttribute('src')).toBeNull()
  })

  it('starts where it was pressed, once the file has loaded', () => {
    act(() => playTrack(track('a.wav'), 40))
    element.dispatchEvent(new Event('loadedmetadata'))
    expect(element.currentTime).toBe(40)
  })

  it('waits for a file only the cloud holds, and plays it once it is here', () => {
    const now = watch()
    act(() => playTrack(track('far.wav', true)))
    expect(now.current).toMatchObject({ waiting: true, playing: false })
    expect(element.getAttribute('src')).toBeNull()
    act(() => togglePlaying())
    expect(now.current.playing).toBe(false)
    act(() => trackArrived())
    expect(now.current).toMatchObject({ waiting: false, playing: true, track: { away: false } })
  })

  it('gives way to a clip with its sound on, and not to a silent one', () => {
    const now = watch()
    act(() => playTrack(track('a.wav')))
    const clip = document.body.appendChild(document.createElement('video'))
    clip.muted = true
    act(() => void clip.dispatchEvent(new Event('play')))
    expect(now.current.playing).toBe(true)
    clip.muted = false
    act(() => void clip.dispatchEvent(new Event('play')))
    expect(now.current.playing).toBe(false)
    clip.remove()
  })

  it('remembers how loud it was', () => {
    act(() => setVolume(0.4, true))
    expect(element.volume).toBe(0.4)
    expect(element.muted).toBe(true)
    expect(localStorage.getItem('kilna.player.volume')).toBe('{"volume":0.4,"muted":true}')
  })
})
