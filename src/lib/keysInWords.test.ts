import { describe, expect, it } from 'vitest'
import i18n from '@/i18n'
import type { JournalEntry, ProfileConfig } from '@/lib/api/types'
import { sentence } from '@/features/journal/JournalFeed'
import music from '@/test/fixtures/profiles/music.json'
import { deletionWords, hitWords } from '@/lib/keysInWords'

/*
 * The profile's words for the keys the record keeps (v0.198). The owner's
 * history read "is released now - it was scheduled", the palette "song ·
 * scored" and "lyrics · v2", the trash "lyrics 13", while the card beside
 * them said "Released", "Lyrics", "Short".
 */

const config = music.config as unknown as ProfileConfig
const t = i18n.t.bind(i18n)

const line = (action: string, params: JournalEntry['params']): JournalEntry => ({
  id: 'j1',
  action,
  params,
  level: 'info',
  entity: 'work',
  entity_id: 'w1',
  occurrences: 1,
  created_at: '2026-12-14T10:00:00.000Z',
  read_at: null,
})

describe('a line of the history', () => {
  it('says a status, a role, a door and a tier in the profile’s words', () => {
    expect(
      sentence(
        line('work.restated', { title: 'Harbour', from: 'scheduled', to: 'released' }),
        t,
        config,
      ),
    ).toBe('“Harbour” is “Released” now - it was “Scheduled”.')
    expect(
      sentence(
        line('version.created', { title: 'Harbour', role: 'style', revision: 4 }),
        t,
        config,
      ),
    ).toBe('Style prompt v4 added to “Harbour”.')
    expect(sentence(line('release.released', { title: 'Harbour', kind: 'short' }), t, config)).toBe(
      '“Harbour” went out as “Short”.',
    )
    for (const action of [
      'release.opened',
      'release.unlisted',
      'release.closed',
      'release.takenDown',
    ])
      expect(sentence(line(action, { title: 'Harbour', kind: 'short' }), t, config)).toContain(
        'The “Short” release of “Harbour”',
      )
    expect(
      sentence(
        line('tier.pinned', { title: 'Harbour', tier: 'clip', reason: 'the hook' }),
        t,
        config,
      ),
    ).toBe('“Harbour” is held at “Strong”: the hook')
  })

  it('says what an undo took back in words, a named gesture by its name', () => {
    expect(sentence(line('undo.done', { action: 'undo.work.update' }), t, config)).toBe(
      'Took back an edit to a work',
    )
    expect(sentence(line('undo.done', { action: 'undo.gesture.keepProposal' }), t, config)).toBe(
      "Took back keeping the assistant's proposal",
    )
    expect(
      sentence(line('undo.doneAbout', { action: 'undo.work.update', name: 'Harbour' }), t, config),
    ).toBe('Took back an edit to a work - “Harbour”')
    expect(sentence(line('undo.again', { action: 'undo.gesture.restoreCuts' }), t, config)).toBe(
      'Did again: the stretches brought back to how they stood',
    )
  })

  it('says a day as a date, and a key the profile no longer knows as itself', () => {
    const laid = sentence(
      line('layout.applied', { count: 2, from: '2026-12-01', to: '2026-12-07' }),
      t,
      config,
    )
    expect(laid).not.toContain('2026-12-01')
    expect(laid).toContain('Dec')

    for (const [action, name] of [
      ['release.notReady', 'date'],
      ['workPlan.moved', 'day'],
    ] as const) {
      const said = sentence(line(action, { title: '2026-12-02', [name]: '2026-12-07' }), t, config)
      expect(said).not.toContain('2026-12-07')
      expect(said).toContain('Dec')
      // A work called by a day keeps its name.
      expect(said).toContain('“2026-12-02”')
    }

    expect(
      sentence(line('work.status', { title: 'Harbour', to: 'gone-from-the-profile' }), t, config),
    ).toBe('“Harbour” moved to “gone-from-the-profile”.')
  })
})

describe('where a palette hit came from', () => {
  it('says a work’s kind and status, a draft’s role, a note’s kind and a chat’s side', () => {
    expect(hitWords({ type: 'work', kind: 'song', status: 'scored' }, config, t)).toBe(
      'Song · Scored',
    )
    expect(hitWords({ type: 'version', role: 'lyrics', revision: 2, label: null }, config, t)).toBe(
      'Lyrics v2',
    )
    expect(
      hitWords({ type: 'version', role: 'lyrics', revision: 2, label: 'Second pass' }, config, t),
    ).toBe('Lyrics v2 · Second pass')
    expect(hitWords({ type: 'note', kind: 'phrase' }, config, t)).toBe('Phrase')
    expect(hitWords({ type: 'message', role: 'assistant' }, config, t)).toBe('Assistant')
    // A work opened lately is known by its name alone.
    expect(hitWords({ type: 'work', kind: '', status: '' }, config, t)).toBe('')
  })
})

describe('what a trashed entry is called', () => {
  it('names a draft, a score, a release and a scene in words', () => {
    expect(
      deletionWords({ type: 'version', role: 'lyrics', revision: 13, label: null }, config, t),
    ).toBe('Lyrics v13')
    expect(deletionWords({ type: 'score', tier: 'clip', total: 81.25 }, config, t)).toMatch(
      /^Strong · 81/,
    )
    expect(deletionWords({ type: 'release', kind: 'short' }, config, t)).toBe('Short')
    expect(deletionWords({ type: 'scene', position: 4, section: 'chorus' }, config, t)).toBe(
      'Scene 4 · chorus',
    )
  })
})
