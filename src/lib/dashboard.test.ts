import { describe, expect, it } from 'vitest'
import type { ProfileConfig, Readiness, ScheduledRelease, ScoredWork } from '@/lib/api/types'
import {
  groupSince,
  NEAREST_LIMIT,
  SCHEDULE_LIMIT,
  aside,
  byReason,
  decide,
  isQuiet,
  subjectOf,
  summarise as summariseWith,
  tally,
} from '@/lib/dashboard'
import { findings, type Finding } from '@/lib/findings'
import { studio } from '@/test/workspace'

const TODAY = '2026-08-27'

/** Read in a space that silences nothing, unless the test says otherwise. */
const summarise = (
  works: readonly ScoredWork[],
  calendar: readonly ScheduledRelease[],
  today: string,
  config: Pick<ProfileConfig, 'work_kinds'> = studio().profile.config,
) => summariseWith(works, calendar, today, config)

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
  it('puts an unready release with a near date among the decisions', () => {
    const summary = summarise([], [release({ readiness: UNREADY })], TODAY)

    expect(summary.decisions).toHaveLength(1)
    expect(summary.decisions[0]?.daysLeft).toBe(2)
  })

  it('leaves a ready release out of the decisions but keeps it in the week', () => {
    const summary = summarise([], [release()], TODAY)

    expect(summary.decisions).toHaveLength(0)
    expect(summary.week).toHaveLength(1)
  })

  it('gathers the plans whose day has passed, ready or not, longest overdue first', () => {
    const summary = summarise(
      [],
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

  /** The rule the catalogue's gaps already carry: only what is still open. */
  it('says nothing about a release that has already gone out', () => {
    const summary = summarise(
      [],
      [release({ released_at: '2026-08-20', scheduled_at: '2026-08-20', readiness: UNREADY })],
      TODAY,
    )

    expect(summary.decisions).toHaveLength(0)
    expect(summary.week).toHaveLength(0)
  })

  it('counts an overdue unready release as the most pressing decision', () => {
    const summary = summarise(
      [],
      [
        release({ id: 'soon', scheduled_at: '2026-08-30', readiness: UNREADY }),
        release({ id: 'late', scheduled_at: '2026-08-25', readiness: UNREADY }),
      ],
      TODAY,
    )

    expect(summary.decisions.map((d) => d.release.id)).toEqual(['late', 'soon'])
    expect(summary.decisions[0]?.daysLeft).toBe(-2)
  })

  it('keeps a far-off gap out of the decisions until its week comes', () => {
    const summary = summarise(
      [],
      [release({ scheduled_at: '2026-10-01', readiness: UNREADY })],
      TODAY,
    )

    expect(summary.decisions).toHaveLength(0)
  })

  it('ignores a release with no date at all', () => {
    const summary = summarise([], [release({ scheduled_at: null, readiness: UNREADY })], TODAY)

    expect(summary.decisions).toHaveLength(0)
    expect(summary.week).toHaveLength(0)
  })

  it('lists unscored work, and not the unscored thing already released', () => {
    const summary = summarise(
      [
        work({ work_id: 'fresh', title: 'Fresh' }),
        work({ work_id: 'gone', title: 'Gone', released: 1 }),
      ],
      [],
      TODAY,
    )

    expect(summary.unscored.map((w) => w.work_id)).toEqual(['fresh'])
  })

  /** The audit of 24.09: the section showed scored work with nothing booked. */
  it('reads the nearest slots as what goes out next, ready or not', () => {
    const summary = summarise(
      [work({ work_id: 'unbooked', total: 90 })],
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
      [],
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

    expect(summarise([], many, TODAY).nearest).toHaveLength(NEAREST_LIMIT)
  })
})

describe('isQuiet', () => {
  it('is quiet with nothing at all', () => {
    expect(isQuiet(summarise([], [], TODAY))).toBe(true)
  })

  /** A finished workspace is quiet, and that is the screen working. */
  it('is quiet when everything is scored, booked and shipped', () => {
    const summary = summarise(
      [work({ total: 40, released: 1, scheduled: 1 })],
      [release({ released_at: '2026-08-20' })],
      TODAY,
    )

    expect(isQuiet(summary)).toBe(true)
  })

  it('is not quiet while one thing still needs something', () => {
    expect(isQuiet(summarise([work()], [], TODAY))).toBe(false)
  })

  it('does not list works to score of a kind not to be reminded of it (v0.268)', () => {
    const config = structuredClone(studio().profile.config)
    config.work_kinds.find((kind) => kind.key === 'song')!.quiet = [{ kind: 'score' }]
    expect(summarise([work()], [], TODAY, config).unscored).toEqual([])
    expect(findings([work()], [], config, TODAY).map((one) => one.kind)).not.toContain('unscored')
  })
})

const CONFIG: Pick<ProfileConfig, 'work_kinds' | 'prompts'> = {
  work_kinds: [
    {
      key: 'song',
      label: 'Song',
      axes: [{ key: 'hook', label: 'Hook', kind: 'scale', weight: 1, scale: 10 }],
    },
  ],
  prompts: [{ key: 'score', label: 'Score it', description: '', template: '', produces: 'score' }],
}

/** The decisions a workspace comes to, read the way the screen reads it. */
function decisionsOf(works: ScoredWork[], calendar: ScheduledRelease[] = []) {
  const summary = summarise(works, calendar, TODAY)
  const standing = findings(works, calendar, CONFIG, TODAY)
  return { decisions: decide(summary, standing, works, studio().profile.config), standing }
}

const SCORED = { total: 40, scored_at: '2026-08-20T10:00:00Z' }

describe('decide', () => {
  it('sends a release nothing has scored to the score, one missing a draft to the versions', () => {
    const { decisions } = decisionsOf(
      [],
      [
        release({ id: 'unscored', work_id: 'a', work_title: 'A', readiness: UNREADY }),
        release({
          id: 'no-lyrics',
          work_id: 'b',
          work_title: 'B',
          scheduled_at: '2026-08-28',
          readiness: {
            checks: [{ need: { kind: 'role', key: 'lyrics' }, done: false }],
            ready: false,
          },
        }),
      ],
    )

    expect(decisions.map((d) => [d.key, d.move, d.tab])).toEqual([
      ['release:no-lyrics', 'open', 'versions'],
      ['release:unscored', 'score', 'score'],
    ])
    expect(decisions[0]?.kind === 'release' && decisions[0].gaps).toEqual([
      { kind: 'role', key: 'lyrics' },
    ])
  })

  it('puts a stale score forward to be re-scored', () => {
    const { decisions } = decisionsOf([work({ ...SCORED, stale: true, scheduled: 1 })])

    expect(decisions.map((d) => [d.move, d.tab])).toEqual([['rescore', 'score']])
  })

  it('puts judged work with nothing booked forward to be scheduled, strongest first', () => {
    const { decisions } = decisionsOf([
      work({ work_id: 'weak', title: 'Weak', ...SCORED, total: 10 }),
      work({ work_id: 'strong', title: 'Strong', ...SCORED, total: 80 }),
    ])

    expect(decisions.map((d) => [d.workId, d.move, d.tab])).toEqual([
      ['strong', 'schedule', 'overview'],
      ['weak', 'schedule', 'overview'],
    ])
    expect(decisions[0]?.kind === 'finding' && decisions[0].total).toBe(80)
  })

  it('stops putting work forward at a length that is still a decision', () => {
    const many = Array.from({ length: SCHEDULE_LIMIT + 4 }, (_, index) =>
      work({ work_id: `w${index}`, title: `Work ${index}`, ...SCORED, total: 50 - index }),
    )

    expect(decisionsOf(many).decisions).toHaveLength(SCHEDULE_LIMIT)
  })

  it('draws one card per work: the date first, then the score, then the slot', () => {
    const { decisions } = decisionsOf(
      [
        work({ work_id: 'booked', title: 'Booked', ...SCORED, stale: true, scheduled: 1 }),
        work({ work_id: 'free', title: 'Free', ...SCORED, stale: true }),
      ],
      [release({ id: 'r-booked', work_id: 'booked', work_title: 'Booked', readiness: UNREADY })],
    )

    expect(decisions.map((d) => [d.workId, d.move])).toEqual([
      ['booked', 'score'],
      ['free', 'rescore'],
    ])
  })

  it('draws nothing for a complaint the person has dismissed', () => {
    const works = [work({ ...SCORED })]

    expect(decide(summarise(works, [], TODAY), [], works, studio().profile.config)).toEqual([])
  })
})

describe('aside', () => {
  it('leaves out what a card or the lead column already says', () => {
    const { decisions, standing } = decisionsOf([
      work({ work_id: 'unscored', title: 'Unscored', total: null }),
      work({ work_id: 'stale', title: 'Stale', ...SCORED, stale: true, scheduled: 1 }),
      work({
        work_id: 'stalled',
        title: 'Stalled',
        ...SCORED,
        updated_at: '2026-06-01T10:00:00Z',
      }),
    ])

    expect(aside(standing, decisions).map((f: Finding) => [f.kind, f.workId])).toEqual([
      ['stale-draft', 'stalled'],
    ])
  })

  /** Said once, somewhere: the stale score a release card displaced is not lost. */
  it('keeps the complaint a release card displaced', () => {
    const { decisions, standing } = decisionsOf(
      [work({ ...SCORED, stale: true, scheduled: 1 })],
      [release({ readiness: UNREADY })],
    )

    expect(aside(standing, decisions).map((f) => f.kind)).toEqual(['stale-score'])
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
