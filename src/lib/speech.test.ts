import { describe, expect, it } from 'vitest'
import { languageOf, spokenLines, voicesFor } from '@/lib/speech'

describe('spokenLines', () => {
  it('says the lines and not the names of the parts', () => {
    expect(spokenLines('[Verse 1]\nThe lamp is low\n\n  Burn on  \n---')).toEqual([
      { line: 1, text: 'The lamp is low' },
      { line: 3, text: 'Burn on' },
    ])
  })

  it('reads markdown as its words', () => {
    const said = (text: string) => spokenLines(text, true).map((line) => line.text)
    expect(said('## The *second* verse')).toEqual(['The second verse'])
    expect(said('> - see [the note](https://example.org) and [[Lamp|the lamp]]')).toEqual([
      'see the note and the lamp',
    ])
    expect(said('| a | b |\n|---|:--|')).toEqual(['a, b'])
  })

  it('keeps an asterisk of a text that is not markdown', () => {
    expect(spokenLines('oh * oh')).toEqual([{ line: 0, text: 'oh * oh' }])
  })
})

describe('the voice', () => {
  it('is of the language most of the text is in', () => {
    expect(languageOf('Маяк считает корабли', 'en')).toBe('ru')
    expect(languageOf('The lamp, маяк', 'en')).toBe('en')
    expect(languageOf('', 'es')).toBe('es')
  })

  it('is one installed here, never one of a service', () => {
    const voices = [
      { name: 'A', lang: 'ru-RU', localService: true },
      { name: 'B', lang: 'ru-RU', localService: false },
      { name: 'C', lang: 'en-US', localService: true },
    ]
    expect(voicesFor(voices, 'ru').map((voice) => voice.name)).toEqual(['A'])
  })
})
