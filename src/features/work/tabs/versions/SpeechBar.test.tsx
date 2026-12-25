import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import { mockBackend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A text read aloud (v1.38). The voice is a stand-in: jsdom has none.
 */

class Utterance {
  text: string
  voice: { name: string } | null = null
  lang = ''
  rate = 1
  onend: (() => void) | null = null
  onerror: ((event: { error: string }) => void) | null = null
  constructor(text: string) {
    this.text = text
  }
}

let said: Utterance[]
let voices: { name: string; lang: string; localService: boolean }[]
const cancel = vi.fn()

const LYRIC = '[Verse]\nThe lamp is low\nBurn on\n\nThe tide is out'

beforeEach(() => {
  said = []
  voices = [
    { name: 'Microsoft Ann Online', lang: 'en-US', localService: false },
    { name: 'Microsoft Zira Desktop - English', lang: 'en-US', localService: true },
  ]
  vi.stubGlobal('SpeechSynthesisUtterance', Utterance)
  vi.stubGlobal('speechSynthesis', {
    getVoices: () => voices,
    speak: (one: Utterance) => said.push(one),
    cancel,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  })
  const place = studio()
  place.versions.find((version) => version.id === IDS.lyrics)!.body = LYRIC
  mockBackend(answersFor(place)).answer('clean_text', ({ text }) => text)
})

afterEach(() => {
  vi.unstubAllGlobals()
})

async function openAloud() {
  const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.lyrics}`)
  await settled(client)
  const main = await screen.findByRole('main')
  fireEvent.click(await within(main).findByRole('button', { name: en.speech.open }))
  return { main, bar: await within(main).findByRole('group', { name: en.speech.title }) }
}

const at = (line: number) =>
  en.speech.line.replace('{{line}}', String(line)).replace('{{count}}', '3')

describe('a text read aloud', () => {
  it('is said line by line, by a voice of this computer, the names of parts left out', async () => {
    const { main, bar } = await openAloud()
    expect(within(bar).getByText(at(1))).toBeInTheDocument()
    expect(said.map((one) => [one.text, one.voice?.name])).toEqual([
      ['The lamp is low', 'Microsoft Zira Desktop - English'],
    ])
    expect(main.querySelector('[data-line="1"]')).toHaveClass('bg-accent-soft')

    act(() => said[0]!.onend?.())
    expect(within(bar).getByText(at(2))).toBeInTheDocument()
    expect(said.at(-1)!.text).toBe('Burn on')
    expect(main.querySelector('[data-line="2"]')).toHaveClass('bg-accent-soft')
    expect(main.querySelector('[data-line="1"]')).not.toHaveClass('bg-accent-soft')
  })

  it('waits at its line when paused, and begins that line again', async () => {
    const { bar } = await openAloud()
    fireEvent.click(within(bar).getByRole('button', { name: en.speech.next }))
    expect(said.at(-1)!.text).toBe('Burn on')

    cancel.mockClear()
    fireEvent.click(within(bar).getByRole('button', { name: en.speech.pause }))
    expect(cancel).toHaveBeenCalled()
    // The end of what was cut short does not move it on.
    act(() => said.at(-1)!.onend?.())
    expect(within(bar).getByText(at(2))).toBeInTheDocument()

    const before = said.length
    fireEvent.click(within(bar).getByRole('button', { name: en.speech.play }))
    expect(said).toHaveLength(before + 1)
    expect(said.at(-1)!.text).toBe('Burn on')
  })

  it('stops after the last line, and goes away when closed', async () => {
    const { main, bar } = await openAloud()
    for (let line = 0; line < 3; line += 1) act(() => said.at(-1)!.onend?.())
    expect(said).toHaveLength(3)
    expect(within(bar).getByRole('button', { name: en.speech.play })).toBeInTheDocument()

    fireEvent.click(within(bar).getByRole('button', { name: en.speech.stop }))
    expect(within(main).queryByRole('group', { name: en.speech.title })).toBeNull()
    expect(main.querySelector('.bg-accent-soft[data-line]')).toBeNull()
  })

  it('says so where the computer has no voice of the language', async () => {
    voices = voices.filter((voice) => !voice.localService)
    const { bar } = await openAloud()
    expect(within(bar).getByText(en.speech.noVoice.other)).toBeInTheDocument()
    expect(said).toEqual([])
  })
})
