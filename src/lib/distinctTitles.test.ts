import { describe, expect, it } from 'vitest'
import { distinctTitles } from './distinctTitles'

/*
 * Titles that begin alike keep what tells them apart in a narrow place
 * (v0.204, walk of 15.12: "Кофе с при…" on three releases in a row).
 */
describe('distinct titles', () => {
  it('folds the start a song shares with its clip, audio and short', () => {
    const shown = distinctTitles([
      'Кофе с приятелем (видео)',
      'Кофе с приятелем (аудио)',
      'Кофе с приятелем (шортс)',
      'Low tide',
    ])
    expect(shown.get('Кофе с приятелем (видео)')).toBe('Кофе… (видео)')
    expect(shown.get('Кофе с приятелем (аудио)')).toBe('Кофе… (аудио)')
    expect(shown.get('Low tide')).toBe('Low tide')
  })

  it('cuts where a word begins, and drops what ends the first word', () => {
    const shown = distinctTitles(['Рерайт: Беркович, Венедиктов', 'Рерайт: Беркович, Вознесенский'])
    expect(shown.get('Рерайт: Беркович, Венедиктов')).toBe('Рерайт… Венедиктов')
  })

  it('folds a derived work against the song whose whole title it begins with', () => {
    const shown = distinctTitles(['Paper Lanterns', 'Paper Lanterns — audio'])
    expect(shown.get('Paper Lanterns')).toBe('Paper Lanterns')
    expect(shown.get('Paper Lanterns — audio')).toBe('Paper… — audio')
  })

  it('leaves alone a short shared start, a title alone, and twins', () => {
    expect(distinctTitles(['Part 1', 'Part 2']).get('Part 1')).toBe('Part 1')
    expect(distinctTitles(['Harbour lights']).get('Harbour lights')).toBe('Harbour lights')
    // The same title twice has nothing to tell apart by.
    const twins = distinctTitles(['Harbour lights', 'Harbour lights'])
    expect(twins.get('Harbour lights')).toBe('Harbour lights')
  })

  it('leaves a title whole where folding would not shorten it', () => {
    // The shared start is the first word itself.
    const shown = distinctTitles(['Lanterns, again', 'Lanterns, once more'])
    expect(shown.get('Lanterns, again')).toBe('Lanterns, again')
  })
})
