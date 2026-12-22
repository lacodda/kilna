import { describe, expect, it } from 'vitest'
import type { Readiness, ScheduledRelease, ScoredWork } from '@/lib/api/types'
import {
  groupSince,
  NEAREST_LIMIT,
  aside,
  byReason,
  inHand,
  isQuiet,
  subjectOf,
  summarise,
  tally,
} from '@/lib/dashboard'
import type { Finding } from '@/lib/findings'
import { studio } from '@/test/workspace'

const TODAY = '2026-08-27'

function work(over: Partial<ScoredWork> = {}): ScoredWork {
  return {
    work_id: 'w1',
    title: 'Harbour lights',
    kind: 'song',
    status: 'draft',
    total: null,
    tier: null,
    scored_at: null,
    stale: false,
    released: 0,
    scheduled: 0,
    updated_at: '2026-08-26T10:00:00Z',
    created_at: '2026-08-20T10:00:00Z',
    collection_id: null,
    tags: [],
    marks: [],
    tier_pinned: false,
    version_count: 0,
    stage: 0,
    bookmarked_at: null,
    publications: [],
    ...over,
  }
}

function release(over: Partial<ScheduledRelease> = {}): ScheduledRelease {
  return {
    id: 'r1',
    work_id: 'w1',
    work_kind: 'song',
    work_stage: 0,
    kind: 'single',
    status: 'planned',
    scheduled_at: '2026-08-29',
    released_at: null,
    url: null,
    slot_pinned_at: null,
    scheduled_time: null,
    time_zone: null,
    availability: null,
    meta: {},
    created_at: TODAY,
    updated_at: TODAY,
    work_title: 'Harbour lights',
    total: 30,
    tier: 'clip',
    readiness: { checks: [], ready: true },
    ...over,
  }
}

const UNREADY: Readiness = { checks: [{ need: { kind: 'score' }, done: false }], ready: false }

describe('summarise', () => {
  it('keeps everything with a slot inside the week, ready or not', () => {
    const summary = summarise(
      [
        release(),
        release({ id: 'unready', scheduled_at: '2026-08-28', readiness: UNREADY }),
        release({ id: 'far', scheduled_at: '2026-10-01' }),
        release({ id: 'undated', scheduled_at: null }),
        release({ id: 'out', scheduled_at: '2026-08-28', released_at: '2026-08-28' }),
      ],
      TODAY,
    )

    expect(summary.week.map((slot) => slot.release.id)).toEqual(['unready', 'r1'])
  })

  it('gathers the plans whose day has passed, ready or not, longest overdue first', () => {
    const summary = summarise(
      [
        release({ id: 'ready', scheduled_at: '2026-08-25' }),
        release({ id: 'unready', scheduled_at: '2026-08-20', readiness: UNREADY }),
        // Today is not passed; a release that went out is not a plan.
        release({ id: 'today', scheduled_at: TODAY }),
        release({
          id: 'out',
          scheduled_at: '2026-08-10',
          released_at: '2026-08-10',
          status: 'released',
        }),
      ],
      TODAY,
    )

    expect(summary.overdue.map((slot) => slot.release.id)).toEqual(['unready', 'ready'])
    expect(isQuiet(summary), 'a passed day is something to answer').toBe(false)
  })

  /** The audit of 24.09: the section showed scored work with nothing booked. */
  it('reads the nearest slots as what goes out next, ready or not', () => {
    const summary = summarise(
      [
        release({ id: 'later', scheduled_at: '2026-09-20' }),
        release({ id: 'soon', scheduled_at: '2026-08-29', readiness: UNREADY }),
        release({ id: 'undated', scheduled_at: null }),
      ],
      TODAY,
    )

    expect(summary.nearest.map((slot) => slot.release.id)).toEqual(['soon', 'later'])
  })

  it('leaves what went out and what is past its date out of the nearest slots', () => {
    const summary = summarise(
      [
        release({ id: 'out', scheduled_at: '2026-08-29', released_at: '2026-08-29' }),
        release({ id: 'late', scheduled_at: '2026-08-20' }),
      ],
      TODAY,
    )

    expect(summary.nearest).toHaveLength(0)
  })

  it('stops the nearest slots at a row of covers', () => {
    const many = Array.from({ length: NEAREST_LIMIT + 3 }, (_, index) =>
      release({ id: `r${index}`, scheduled_at: `2026-09-${String(10 + index)}` }),
    )

    expect(summarise(many, TODAY).nearest).toHaveLength(NEAREST_LIMIT)
  })
})

describe('isQuiet', () => {
  it('is quiet with nothing on the calendar, or nothing left on it', () => {
    expect(isQuiet(summarise([], TODAY))).toBe(true)
    expect(isQuiet(summarise([release({ released_at: '2026-08-20' })], TODAY))).toBe(true)
    expect(isQuiet(summarise([release()], TODAY))).toBe(false)
  })
})

describe('inHand', () => {
  const { config } = studio().profile
  const songs = (works: ScoredWork[], calendar: ScheduledRelease[] = []) =>
    inHand(works, calendar, config).flatMap((one) => one.works.map((row) => row.work_id))

  it('holds what has begun and is not done, by the stage its author gave it', () => {
    expect(
      songs([
        work({ work_id: 'idea' }),
        work({ work_id: 'begun', stage: 25 }),
        work({ work_id: 'final', stage: 100 }),
        work({ work_id: 'out', stage: 50, released: 1 }),
      ]),
    ).toEqual(['begun'])
  })

  it('takes an idea that is starred or has a day', () => {
    expect(
      songs(
        [
          work({ work_id: 'starred', bookmarked_at: TODAY }),
          work({ work_id: 'booked' }),
          work({ work_id: 'idea' }),
        ],
        [release({ work_id: 'booked' })],
      ),
    ).toEqual(['booked', 'starred'])
  })

  it('leaves out what was set aside by hand, and a song that went out as its audio', () => {
    const calendar = [
      release({
        work_id: 'audio',
        work_kind: 'audio',
        status: 'released',
        released_at: '2026-08-20',
      }),
    ]
    expect(
      songs(
        [
          work({ work_id: 'shelved', stage: 50, status: 'shelved' }),
          work({ work_id: 'sung', stage: 75, publications: ['audio'] }),
        ],
        calendar,
      ),
    ).toEqual([])
  })

  it('reads a status nobody derives as nothing said, where every status is so', () => {
    const plain = structuredClone(config)
    const song = plain.work_kinds.find((kind) => kind.key === 'song')!
    song.statuses = song.statuses!.map((status) => ({ ...status, derive: 'manual' }))
    expect(inHand([work({ stage: 25 })], [], plain)).toHaveLength(1)
  })

  it('goes kind by kind in the profile order, and names no kind with nothing in hand', () => {
    const kinds = inHand(
      [work({ work_id: 'clip', kind: 'video', stage: 25 }), work({ work_id: 'song', stage: 25 })],
      [],
      config,
    ).map((one) => one.kind.key)
    expect(kinds).toEqual(['song', 'video'])
  })

  it('puts the nearest day first, then the starred, then the last touched', () => {
    expect(
      songs(
        [
          work({ work_id: 'old', stage: 25, updated_at: '2026-08-01T10:00:00Z' }),
          work({ work_id: 'new', stage: 25 }),
          work({ work_id: 'starred', stage: 25, bookmarked_at: TODAY, updated_at: '2026-07-01' }),
          work({ work_id: 'later', stage: 25 }),
          work({ work_id: 'soon', stage: 25 }),
        ],
        [
          release({ id: 'a', work_id: 'later', scheduled_at: '2026-09-20' }),
          release({ id: 'b', work_id: 'soon' }),
        ],
      ),
    ).toEqual(['soon', 'later', 'starred', 'new', 'old'])
  })
})

describe('aside', () => {
  it('leaves out only the unscored, which the catalogue counts', () => {
    const one = (kind: Finding['kind']): Finding => ({
      kind,
      workId: 'w1',
      title: 'Harbour lights',
      complaint: kind,
    })
    expect(
      aside([one('unscored'), one('ready-unscheduled'), one('stale-score')]).map((f) => f.kind),
    ).toEqual(['ready-unscheduled', 'stale-score'])
  })
})

describe('byReason', () => {
  const one = (kind: Finding['kind'], workId: string): Finding => ({
    kind,
    workId,
    title: workId,
    complaint: `${kind}:${workId}`,
  })

  it('groups by reason, a day coming or gone first, each in the order found (v0.197)', () => {
    const groups = byReason([
      one('stale-draft', 'a'),
      one('no-link', 'b'),
      one('stale-draft', 'c'),
      one('work-plan-due', 'd'),
      one('stale-score', 'e'),
    ])
    expect(groups.map((group) => [group.kind, group.dated])).toEqual([
      ['work-plan-due', true],
      ['no-link', true],
      ['stale-score', false],
      ['stale-draft', false],
    ])
    expect(groups.at(-1)?.findings.map((finding) => finding.workId)).toEqual(['a', 'c'])
  })
})

const SCORED = { total: 40, scored_at: '2026-08-20T10:00:00Z' }

describe('tally', () => {
  it('counts the catalogue, what is judged, what is not, and what went out', () => {
    expect(
      tally([
        work({ work_id: 'a', ...SCORED }),
        work({ work_id: 'b', ...SCORED, released: 2 }),
        work({ work_id: 'c' }),
        work({ work_id: 'd', released: 1 }),
      ]),
    ).toEqual({ works: 4, scored: 2, unscored: 1, released: 2 })
  })
})

describe('subjectOf', () => {
  it('reads the action and the work back out of a task key', () => {
    expect(subjectOf('score:w1')).toEqual({ action: 'score', workId: 'w1' })
    expect(subjectOf('prompts:w1:sc1:still')).toEqual({ action: 'prompts', workId: 'w1' })
  })

  it('reads no work out of a task about a comment, a screenshot or a release', () => {
    expect(subjectOf('reply:comment:c1')).toEqual({ action: 'reply', workId: null })
    expect(subjectOf('read:channel:yt:p1')).toEqual({ action: 'read', workId: null })
    expect(subjectOf('release-meta:release:r1')).toEqual({ action: 'release-meta', workId: null })
    // A board's task is about its publication, named third.
    expect(subjectOf('cover-ideas:cover:w1')).toEqual({ action: 'cover-ideas', workId: 'w1' })
  })
})

describe('groupSince', () => {
  it('reads lines of one action as their newest, in the order they came', () => {
    const line = (id: string, action: string) => ({ id, action })
    expect(
      groupSince([
        line('5', 'version.created'),
        line('4', 'release.slipped'),
        line('3', 'version.created'),
        line('2', 'version.created'),
        line('1', 'release.slipped'),
      ]),
    ).toEqual([
      { newest: line('5', 'version.created'), alike: 2 },
      { newest: line('4', 'release.slipped'), alike: 1 },
    ])
  })

  it('leaves a line that stands alone as it is', () => {
    expect(groupSince([{ action: 'score.added' }])).toEqual([
      { newest: { action: 'score.added' }, alike: 0 },
    ])
    expect(groupSince([])).toEqual([])
  })
})
