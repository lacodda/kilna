import { useEffect, useEffectEvent, useState } from 'react'
import type { SpokenLine } from '@/lib/speech'

/** Whether this window can speak at all. */
export const canSpeak = (): boolean =>
  typeof speechSynthesis !== 'undefined' && typeof SpeechSynthesisUtterance !== 'undefined'

/** The voices of the system, which it may take a moment to name. */
export function useVoices(): readonly SpeechSynthesisVoice[] {
  const [voices, setVoices] = useState<readonly SpeechSynthesisVoice[]>(() =>
    canSpeak() ? speechSynthesis.getVoices() : [],
  )
  useEffect(() => {
    if (!canSpeak()) return
    const system = speechSynthesis
    const read = () => setVoices(system.getVoices())
    system.addEventListener('voiceschanged', read)
    return () => system.removeEventListener('voiceschanged', read)
  }, [])
  return voices
}

export interface Reading {
  /** Which of the lines is being said, or waits where the reading was paused. */
  at: number
  playing: boolean
  play: () => void
  pause: () => void
  /** To a line of the text, by its place among those that are said. */
  go: (at: number) => void
}

/**
 * Lines said one after another, a line at a time: which one is being said is
 * known without asking the voice, and a pause goes back to the start of its
 * line, which is where a listener wants to pick it up. Another voice, another
 * pace and the words of the line itself take hold at once; a line typed
 * elsewhere in the text does not stop it.
 */
export function useReadAloud({
  lines,
  from,
  voice,
  rate,
  onFailed,
}: {
  lines: readonly SpokenLine[]
  /** Where it begins, by place among the lines. */
  from: number
  voice: SpeechSynthesisVoice | undefined
  rate: number
  onFailed: (cause: string) => void
}): Reading {
  const [place, setPlace] = useState(from)
  const [playing, setPlaying] = useState(true)
  const last = lines.length - 1
  const at = Math.max(0, Math.min(place, last))
  const text = lines[at]?.text

  const ended = useEffectEvent(() => {
    if (at < last) setPlace(at + 1)
    else {
      setPlaying(false)
      setPlace(0)
    }
  })
  const failed = useEffectEvent((cause: string) => {
    setPlaying(false)
    onFailed(cause)
  })

  useEffect(() => {
    if (!playing || text === undefined || voice === undefined || !canSpeak()) return
    const system = speechSynthesis
    const said = new SpeechSynthesisUtterance(text)
    said.voice = voice
    said.lang = voice.lang
    said.rate = rate
    let current = true
    said.onend = () => {
      if (current) ended()
    }
    said.onerror = (event) => {
      // Cut short by the next one, which is no failure.
      if (current && event.error !== 'canceled' && event.error !== 'interrupted') {
        failed(event.error)
      }
    }
    system.speak(said)
    return () => {
      current = false
      system.cancel()
    }
  }, [playing, at, text, voice, rate])

  return {
    at,
    playing: playing && voice !== undefined,
    play: () => setPlaying(true),
    pause: () => setPlaying(false),
    go: (next) => setPlace(Math.max(0, Math.min(next, last))),
  }
}
