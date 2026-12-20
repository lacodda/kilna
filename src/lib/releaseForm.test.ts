import { describe, expect, it } from 'vitest'
import type { Release } from '@/lib/api/types'
import { afterChanges, changesOf, draftOf, rebase, sameDraft } from '@/lib/releaseForm'

function release(fields: Partial<Release> = {}): Release {
  return {
    id: 'r1',
    work_id: 'w1',
    kind: 'youtube',
    status: 'planned',
    scheduled_at: '2026-10-02',
    released_at: null,
    url: null,
    slot_pinned_at: null,
    scheduled_time: null,
    time_zone: null,
    availability: null,
    meta: {},
    created_at: '2026-09-01T10:00:00Z',
    updated_at: '2026-09-01T10:00:00Z',
    ...fields,
  }
}

describe('draftOf', () => {
  it('reads an empty date and an empty link as empty boxes', () => {
    expect(draftOf(release({ scheduled_at: null }))).toEqual({
      kind: 'youtube',
      date: '',
      time: '',
      zone: '',
      url: '',
      pinned: false,
      out: '',
    })
  })

  it('reads the day a release went out, and none of one that has not', () => {
    const out = { status: 'released', released_at: '2026-10-01T12:00:00Z' }
    expect(draftOf(release(out)).out).toBe('2026-10-01')
    expect(draftOf(release({ ...out, status: 'planned' })).out).toBe('')
  })

  it('reads a pinned date as kept', () => {
    expect(draftOf(release({ slot_pinned_at: '2026-09-02T10:00:00Z' })).pinned).toBe(true)
  })
})

describe('changesOf', () => {
  // A form left the way it was found must write nothing: no journal line, and
  // no undo offered for a change that did not happen.
  it('is null for a draft nobody changed', () => {
    const r = release({ url: 'https://example.com/v' })
    expect(changesOf(r, draftOf(r))).toBeNull()
  })

  it('sends only the field that changed', () => {
    const r = release()
    expect(changesOf(r, { ...draftOf(r), date: '2026-10-05' })).toEqual({
      patch: { scheduled_at: '2026-10-05' },
      pin: null,
    })
  })

  it('reads an emptied date as a return to the queue', () => {
    const r = release()
    expect(changesOf(r, { ...draftOf(r), date: '' })?.patch).toEqual({ scheduled_at: null })
  })

  it('trims a pasted link, and counts spaces alone as no link', () => {
    const r = release({ url: 'https://example.com/v' })
    expect(changesOf(r, { ...draftOf(r), url: '  https://example.com/v  ' })).toBeNull()
    expect(changesOf(r, { ...draftOf(r), url: '   ' })?.patch).toEqual({ url: null })
  })

  it('does not clear the kind when the profile offers none', () => {
    const r = release()
    expect(changesOf(r, { ...draftOf(r), kind: '' })).toBeNull()
  })

  it('asks for the pin on its own when only the pin moved', () => {
    const r = release()
    expect(changesOf(r, { ...draftOf(r), pinned: true })).toEqual({ patch: null, pin: true })
  })

  // A pin describes a date that was decided; the backend drops it with the
  // date, and refuses one on a release that has none.
  it('asks for no pin when the date is being cleared', () => {
    const r = release({ slot_pinned_at: '2026-09-02T10:00:00Z' })
    expect(changesOf(r, { ...draftOf(r), date: '', pinned: false })).toEqual({
      patch: { scheduled_at: null },
      pin: null,
    })
    expect(
      changesOf(release({ scheduled_at: null }), { ...draftOf(r), date: '', pinned: true }),
    ).toBeNull()
  })

  it('pins a date given in the same edit', () => {
    const r = release({ scheduled_at: null })
    expect(changesOf(r, { ...draftOf(r), date: '2026-10-05', pinned: true })).toEqual({
      patch: { scheduled_at: '2026-10-05' },
      pin: true,
    })
  })
})

describe('changesOf, the day it went out', () => {
  const r = release({ status: 'released', released_at: '2026-10-02T12:00:00Z' })

  it('sends the day set right, and never an emptied one', () => {
    expect(changesOf(r, draftOf(r))).toBeNull()
    expect(changesOf(r, { ...draftOf(r), out: '2026-09-30' })).toEqual({
      patch: { released_at: '2026-09-30' },
      pin: null,
    })
    expect(changesOf(r, { ...draftOf(r), out: '' })).toBeNull()
  })

  it('moves the day it is drawn on with it, so neither is sent again', () => {
    const right = { ...draftOf(r), out: '2026-09-30' }
    const held = afterChanges(r, changesOf(r, right)!)
    expect(held.scheduled_at).toBe('2026-09-30')
    expect(changesOf(held, draftOf(held))).toBeNull()
    expect(draftOf(held).out).toBe('2026-09-30')
  })
})

describe('changesOf, the hour and its zone', () => {
  it('says a first time typed in the zone of this machine', () => {
    const r = release()
    const patch = changesOf(r, { ...draftOf(r), time: '11:00' })?.patch
    expect(patch?.scheduled_time).toBe('11:00')
    expect(typeof patch?.time_zone).toBe('string')
    expect(patch?.time_zone).not.toBe('')
  })

  it('says a time in the zone picked for it, and moves the zone alone', () => {
    const r = release()
    expect(changesOf(r, { ...draftOf(r), time: '11:00', zone: 'America/Asuncion' })?.patch).toEqual(
      { scheduled_time: '11:00', time_zone: 'America/Asuncion' },
    )

    const timed = release({ scheduled_time: '11:00', time_zone: 'America/Asuncion' })
    expect(changesOf(timed, { ...draftOf(timed), zone: 'Europe/Moscow' })?.patch).toEqual({
      time_zone: 'Europe/Moscow',
    })
  })

  it('keeps the zone a release has when only the time moves', () => {
    const timed = release({ scheduled_time: '11:00', time_zone: 'Europe/Moscow' })
    expect(changesOf(timed, { ...draftOf(timed), time: '12:00' })?.patch).toEqual({
      scheduled_time: '12:00',
    })
  })
})

describe('afterChanges', () => {
  it('asks for nothing twice: a day sent is not sent again with the link', () => {
    // A day picked, then a link left before the first save came back.
    const held = release({ scheduled_at: null })
    const picked = { ...draftOf(held), date: '2026-10-09' }
    const first = changesOf(held, picked)!
    expect(first.patch).toEqual({ scheduled_at: '2026-10-09' })

    const typed = { ...picked, url: 'https://example.test/v' }
    // Against the release as it was handed, the day goes out again...
    expect(changesOf(held, typed)!.patch).toEqual({
      scheduled_at: '2026-10-09',
      url: 'https://example.test/v',
    })
    // ...and against what was asked for already, only the link does.
    expect(changesOf(afterChanges(held, first), typed)!.patch).toEqual({
      url: 'https://example.test/v',
    })
  })

  it('holds a date asked to be emptied as empty, and a pin asked for as there', () => {
    const held = release({ scheduled_at: '2026-10-02' })
    expect(afterChanges(held, { patch: { scheduled_at: null }, pin: null }).scheduled_at).toBeNull()
    const pinned = afterChanges(held, { patch: null, pin: true })
    expect(pinned.slot_pinned_at).not.toBeNull()
    expect(changesOf(pinned, { ...draftOf(held), pinned: true })).toBeNull()
    expect(afterChanges(pinned, { patch: null, pin: false }).slot_pinned_at).toBeNull()
  })
})

describe('sameDraft', () => {
  it('tells a moved date from the release it was drawn from', () => {
    const r = release()
    expect(sameDraft(draftOf(r), draftOf(r))).toBe(true)
    expect(sameDraft(draftOf(r), { ...draftOf(r), date: '2026-10-03' })).toBe(false)
    expect(sameDraft(draftOf(r), { ...draftOf(r), out: '2026-10-03' })).toBe(false)
  })
})

describe('rebase', () => {
  const from = draftOf(release())

  // The date picked a moment ago comes back saved while a link is still being
  // typed: the date follows the store, the link stays as typed.
  it('keeps what is being typed in a field the store did not move', () => {
    const typing = { ...from, url: 'https://exa' }
    const to = { ...from, date: '2026-10-05' }
    expect(rebase(typing, from, to)).toEqual({ ...from, date: '2026-10-05', url: 'https://exa' })
  })

  it('takes the stored value of a field the store moved', () => {
    const typing = { ...from, date: '2026-10-09' }
    const to = { ...from, date: '2026-10-05' }
    expect(rebase(typing, from, to).date).toBe('2026-10-05')
  })
})
