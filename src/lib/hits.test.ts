import { describe, expect, it } from 'vitest'
import type { Hit } from '@/lib/api/types'
import { hrefOfHit } from '@/lib/hits'

const hit = (over: Partial<Hit>): Hit => ({
  kind: 'work',
  entity_id: 'e1',
  work_id: 'w1',
  work_title: 'Harbour lights',
  title: 'Harbour lights',
  about: { type: 'work', kind: 'song', status: 'draft' },
  rank: 0,
  ...over,
})

describe('hrefOfHit', () => {
  it('opens a work as any work opens, and a version on the versions tab', () => {
    // A work found by its title opens on the tab its kind opens on (v0.196).
    expect(hrefOfHit(hit({ kind: 'work' }))).toBe('/works/w1')
    expect(hrefOfHit(hit({ kind: 'version', entity_id: 'v1' }))).toBe(
      '/works/w1/versions?version=v1',
    )
  })

  it('opens a note on the notes screen by its own id, with or without a work', () => {
    expect(hrefOfHit(hit({ kind: 'note', entity_id: 'n1' }))).toBe('/notes/n1')
    expect(hrefOfHit(hit({ kind: 'note', entity_id: 'n2', work_id: null }))).toBe('/notes/n2')
  })

  it('opens a note of a kind of card on the Canon screen', () => {
    const card = hit({ kind: 'note', entity_id: 'n3', about: { type: 'note', kind: 'character' } })
    expect(hrefOfHit(card, ['character'])).toBe('/canon/n3')
    expect(hrefOfHit(card, ['place'])).toBe('/notes/n3')
  })

  it('opens a comment on the comments screen by its own id', () => {
    expect(hrefOfHit(hit({ kind: 'comment', entity_id: 'c1' }))).toBe('/comments/c1')
  })

  it('opens a term on the register', () => {
    const term = hit({
      kind: 'term',
      entity_id: 't1',
      work_id: null,
      about: { type: 'term', kind: 'noun', strictness: 'ban' },
    })
    expect(hrefOfHit(term)).toBe('/register/t1')
  })
})
