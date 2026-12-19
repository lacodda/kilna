import { describe, expect, it } from 'vitest'
import { splitTitles } from './splitTitles'

describe('splitTitles', () => {
  it('keeps the bracket that tells a song’s publications apart', () => {
    const parted = splitTitles([
      'Coffee with a friend (video)',
      'Coffee with a friend (short)',
      'Coffee with a friend (short 2)',
      'Coffee with a friend (short 3)',
    ])
    expect(parted.get('Coffee with a friend (video)')).toEqual({
      head: 'Coffee with a friend',
      tail: ' (video)',
    })
    expect(parted.get('Coffee with a friend (short 2)')).toEqual({
      head: 'Coffee with a friend',
      tail: ' (short 2)',
    })
  })

  it('cuts where a word begins, never inside one', () => {
    const parted = splitTitles(['Harbour: Winterson', 'Harbour: Winterbourne'])
    expect(parted.get('Harbour: Winterson')).toEqual({ head: 'Harbour:', tail: ' Winterson' })
  })

  it('loses nothing: the parts are the title', () => {
    const titles = ['Part 1', 'Part 2', 'Lanterns, again', 'Lanterns, once more', 'Paper (a) boat']
    for (const [title, { head, tail }] of splitTitles(titles)) expect(head + tail).toBe(title)
  })

  it('leaves whole what no other begins like, and what another only adds to', () => {
    const parted = splitTitles(['Harbour lights', 'Paper Lanterns', 'Paper Lanterns - audio'])
    expect(parted.get('Harbour lights')).toEqual({ head: 'Harbour lights', tail: '' })
    expect(parted.get('Paper Lanterns')).toEqual({ head: 'Paper Lanterns', tail: '' })
    expect(parted.get('Paper Lanterns - audio')).toEqual({
      head: 'Paper Lanterns',
      tail: ' - audio',
    })
  })
})
