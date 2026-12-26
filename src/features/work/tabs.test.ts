import { describe, expect, it } from 'vitest'
import {
  type CardFacts,
  DEFAULT_TAB,
  factsOf,
  isTab,
  NOTHING_COUNTED,
  openingTab,
  type Tab,
  TABS,
  arrangementOf,
  inOrder,
  tabsToArrange,
  tabCounts,
  tabsOf,
  tabsOfKind,
} from '@/features/work/tabs'
import type { CardCounts, ProfileConfig, Work } from '@/lib/api/types'
import { CARD_TABS } from '@/test/places'
import { answersFor, coverOf, IDS, studio } from '@/test/workspace'

/** Facts with nothing named and nothing held, and whatever a test sets. */
function facts(
  names: Partial<CardFacts['names']> = {},
  holds: Partial<CardFacts['holds']> = {},
): CardFacts {
  return {
    names: {
      roles: false,
      axes: false,
      storyboard: false,
      doors: false,
      cover: false,
      frame: false,
      folder: false,
      excerpt: false,
      lab: false,
      conception: false,
      ...names,
    },
    holds: {
      versions: false,
      scores: false,
      scenes: false,
      files: false,
      trials: false,
      conception: false,
      links: false,
      cover: false,
      frame: false,
      comments: false,
      splice: false,
      ...holds,
    },
  }
}

describe("the card's tabs", () => {
  it('leave out a storyboard a kind has not got, and a splice a work was not cut from', () => {
    const bare = tabsOf(facts())
    expect(bare).not.toContain('scenes')
    expect(bare).not.toContain('cuts')
    expect(tabsOf(facts({ storyboard: true }))).toContain('scenes')
    expect(tabsOf(facts({}, { splice: true }))).toContain('cuts')
    // In the list's order, whatever is left out.
    const everything = facts(
      {
        roles: true,
        axes: true,
        storyboard: true,
        doors: true,
        cover: true,
        frame: true,
        lab: true,
        conception: true,
      },
      { splice: true, links: true },
    )
    // The Build tab needs the renderer installed (v0.149).
    expect(tabsOf({ ...everything, renderer: true })).toEqual([...TABS])
    expect(tabsOf(everything)).not.toContain('build')
  })

  it('stand where the kind names what each is for', () => {
    const rules: [keyof CardFacts['names'], ...Tab[]][] = [
      ['roles', 'versions'],
      ['axes', 'score'],
      ['storyboard', 'scenes'],
      ['doors', 'files'],
      ['folder', 'files'],
      ['cover', 'cover'],
      ['frame', 'frame'],
      ['conception', 'conception'],
      ['doors', 'comments'],
    ]
    for (const [name, ...tabs] of rules) {
      const drawn = tabsOf(facts({ [name]: true }))
      for (const tab of tabs) expect(drawn, `${name} draws ${tab}`).toContain(tab)
      expect(tabsOf(facts()).filter((tab) => tabs.includes(tab))).toEqual([])
    }
  })

  it('stand where the work holds rows only they show, whatever its kind names', () => {
    const rules: [keyof CardFacts['holds'], Tab][] = [
      ['versions', 'versions'],
      ['scores', 'score'],
      ['scenes', 'scenes'],
      ['files', 'files'],
      ['cover', 'cover'],
      ['splice', 'cuts'],
      ['conception', 'conception'],
    ]
    for (const [held, tab] of rules) {
      expect(tabsOf(facts({}, { [held]: true })), `holding ${held}`).toContain(tab)
    }
    // Nothing is held in a frame a kind does not name: the backend refuses one.
    expect(tabsOf(facts({}, { cover: true, files: true }))).not.toContain('frame')
  })

  it('leave a card without the tabs its kind has nothing for (v0.117)', () => {
    const config = studio().profile.config
    const nothing = { ...NOTHING_COUNTED }
    const tabsFor = (kind: string, counts: CardCounts = nothing) =>
      tabsOf(factsOf(config, { kind, cover: coverOf() }, counts))

    // A clip, an audio release and a short are not prepared on a conception:
    // no Conception tab until one holds a note from before.
    for (const kind of ['video', 'audio', 'short']) {
      expect(tabsFor(kind), kind).not.toContain('conception')
      expect(tabsFor(kind, { ...nothing, notes: 1 }), `${kind} with a note`).toContain('conception')
    }
    expect(tabsFor('song')).toContain('conception')

    // What does not go out itself has no comments, whatever was counted
    // under what is made from it.
    for (const kind of ['song', 'experiment']) {
      expect(tabsFor(kind, { ...nothing, comments: 3, comments_waiting: 1 }), kind).not.toContain(
        'comments',
      )
    }
    expect(tabsFor('video')).toContain('comments')

    // An experiment's links appear with its first link; a song always has
    // the tab, since making something from it starts there.
    expect(tabsFor('experiment')).not.toContain('links')
    expect(tabsFor('experiment', { ...nothing, derived: 1 })).toContain('links')
    expect(tabsFor('song')).toContain('links')
  })

  it('open on the tab the kind names, and on the overview when it names none it knows', () => {
    const config = studio().profile.config
    expect(openingTab(config, 'song')).toBe(DEFAULT_TAB)

    const chose: ProfileConfig = {
      ...config,
      work_kinds: config.work_kinds.map((kind) =>
        kind.key === 'song'
          ? { ...kind, open_on: 'versions' }
          : kind.key === 'short'
            ? { ...kind, open_on: 'lyrics' }
            : kind,
      ),
    }
    expect(openingTab(chose, 'song')).toBe('versions')
    // A word this build does not draw, and a kind the profile does not know.
    expect(openingTab(chose, 'short')).toBe(DEFAULT_TAB)
    expect(openingTab(chose, 'gone')).toBe(DEFAULT_TAB)
    // Each kind its own: choosing for songs leaves the clips where they were.
    expect(openingTab(chose, 'video')).toBe(DEFAULT_TAB)
  })

  it('offer each kind the tabs every work of it draws, its own making included', () => {
    const config = studio().profile.config
    const song = tabsOfKind(config, 'song')
    expect(song).toContain('versions')
    expect(song).toContain('score')
    // A song goes out as what is made from it: no board, cover or frame.
    for (const tab of ['scenes', 'cover', 'frame'] as const) {
      expect(song, `a song has no ${tab}`).not.toContain(tab)
    }
    // Its files are the ones in its folder on disk (v0.93).
    expect(song).toContain('files')
    // A short is made on its board, and may open there.
    expect(tabsOfKind(config, 'short')).toContain('scenes')
    expect(tabsOfKind(config, 'audio')).toContain('frame')
    // A splice is a fact of one work, never of its kind.
    for (const kind of config.work_kinds) {
      expect(tabsOfKind(config, kind.key)).not.toContain('cuts')
      expect(tabsOfKind(config, kind.key)[0]).toBe(DEFAULT_TAB)
    }
  })

  it('know a tab by its name and nothing else', () => {
    expect(isTab('versions')).toBe(true)
    expect(isTab('frame')).toBe(true)
    expect(isTab('lyrics')).toBe(false)
    expect(isTab(undefined)).toBe(false)
  })

  it('are each opened by the smoke test', () => {
    const opened = new Set(CARD_TABS.map(([, tab]) => tab))
    expect(TABS.filter((tab) => !opened.has(tab))).toEqual([])
  })

  describe('read off a work of the studio', () => {
    const workspace = studio()
    const config = workspace.profile.config
    const answers = answersFor(workspace)
    const workOf = (id: string) => workspace.works.find((one) => one.id === id)!
    const countsOf = (id: string) => answers.card_counts!({ workId: id }) as CardCounts
    const drawn = (id: string, counts: CardCounts = countsOf(id)) =>
      tabsOf(factsOf(config, workOf(id), counts))

    it('give a song its text, its score and its folder, and nothing it goes out with', () => {
      // A song goes out only as what is made from it (ADR 0047); its files
      // are the ones in its folder on disk (v0.93, ADR 0057).
      expect(drawn(IDS.song)).toEqual([
        'overview',
        'conception',
        'versions',
        'score',
        'files',
        'links',
        'assistant',
        'history',
      ])
    })

    it('give an audio release its cover, its frame and its doors, and no board or score', () => {
      const audio = drawn(IDS.audio)
      for (const tab of ['cover', 'frame', 'files'] as const) {
        expect(audio).toContain(tab)
      }
      // It is its song, whole: no text of its own, so no Versions, and not
      // prepared on a conception either (v0.117).
      expect(audio).not.toContain('versions')
      expect(audio).not.toContain('conception')
      expect(audio).not.toContain('scenes')
      expect(audio).not.toContain('score')
      // Made from its song whole, under one frame: there is nothing to cut.
      expect(audio).not.toContain('cuts')
    })

    it('give a video its board and its cover, and no frame', () => {
      const video = drawn(IDS.video)
      for (const tab of ['versions', 'scenes', 'cover', 'cuts', 'score', 'files'] as const) {
        expect(video).toContain(tab)
      }
      expect(video).not.toContain('frame')
    })

    it('keep a tab a song holds rows for, though its kind no longer names it', () => {
      const song = countsOf(IDS.song)
      const unfoldered: ProfileConfig = {
        ...config,
        work_kinds: config.work_kinds.map((kind) => ({ ...kind, folder: null })),
      }
      expect(tabsOf(factsOf(unfoldered, workOf(IDS.song), song))).not.toContain('files')
      expect(tabsOf(factsOf(unfoldered, workOf(IDS.song), { ...song, files: 2 }))).toContain(
        'files',
      )
      expect(drawn(IDS.song, { ...song, scenes: 3 })).toContain('scenes')
      const covered: Work = { ...workOf(IDS.song), cover: coverOf({ picture: 'a lantern' }) }
      expect(tabsOf(factsOf(config, covered, song))).toContain('cover')
      // A block written as nothing is nothing held.
      const blank: Work = { ...workOf(IDS.song), cover: coverOf({ picture: '  ' }) }
      expect(tabsOf(factsOf(config, blank, song))).not.toContain('cover')
    })

    it('trust an address until the counts are in', () => {
      // No counts at all - `drawn` would count them.
      const unknown = tabsOf(factsOf(config, workOf(IDS.song)))
      for (const tab of ['files', 'scenes', 'cuts'] as const) {
        expect(unknown).toContain(tab)
      }
      // What the kind and the work say is known already.
      expect(unknown).not.toContain('frame')
      expect(unknown).not.toContain('cover')
      // The bar is drawn from what is known.
      expect(drawn(IDS.song, NOTHING_COUNTED)).not.toContain('releases')
    })
  })

  describe('carry the numbers the card counted', () => {
    const none = NOTHING_COUNTED

    it('beside the tab that lists them, and nowhere there is nothing', () => {
      expect(tabCounts(none)).toEqual({})
      const shown = tabCounts({ ...none, versions: 14, scores: 3, files: 7, history: 2 })
      expect(shown).toEqual({
        versions: { value: 14, waiting: false },
        score: { value: 3, waiting: false },
        files: { value: 7, waiting: false },
        history: { value: 2, waiting: false },
      })
      expect(shown.overview).toBeUndefined()
      expect(shown.assistant).toBeUndefined()
    })

    it('counting links made either way', () => {
      expect(tabCounts({ ...none, sources: 1 }).links?.value).toBe(1)
      expect(tabCounts({ ...none, sources: 1, derived: 2 }).links?.value).toBe(3)
    })

    it('saying how many comments wait when any do, and how many in all when none do', () => {
      expect(tabCounts({ ...none, comments: 5, comments_waiting: 2 }).comments).toEqual({
        value: 2,
        waiting: true,
      })
      expect(tabCounts({ ...none, comments: 5 }).comments).toEqual({ value: 5, waiting: false })
    })
  })

  it('stand in the order a kind asks for, the overview first (v1.40)', () => {
    const arranged = [
      { key: 'files' },
      { key: 'overview' },
      { key: 'nowhere' },
      { key: 'versions' },
    ]
    expect(inOrder([])).toEqual([...TABS])
    const order = inOrder(arranged)
    expect(order.slice(0, 2)).toEqual(['overview', 'conception'])
    expect(order.indexOf('files')).toBeLessThan(order.indexOf('versions'))
    // One the kind does not name follows the tab it follows by default.
    expect(order[order.indexOf('versions') + 1]).toBe('trials')
    expect(order[order.indexOf('files') + 1]).toBe('links')
    expect([...order].sort()).toEqual([...TABS].sort())
  })

  it('leave out a hidden tab, and bring it back on a work that holds something there', () => {
    const arranged = [
      { key: 'score', hidden: true },
      { key: 'history', hidden: true },
    ]
    const names = { roles: true, axes: true }
    expect(tabsOf({ ...facts(names), arranged })).not.toContain('score')
    expect(tabsOf({ ...facts(names, { scores: true }), arranged })).toContain('score')
    // The history is read elsewhere too: hidden, it stays hidden.
    expect(tabsOf({ ...facts(names, { scores: true }), arranged })).not.toContain('history')
    // The overview is where an empty card opens, whatever the profile says.
    expect(tabsOf({ ...facts(), arranged: [{ key: 'overview', hidden: true }] })).toContain(
      'overview',
    )
  })

  it('trust the address of a hidden tab until the counts can say it is empty', () => {
    const config = structuredClone(studio().profile.config)
    config.work_kinds[0]!.tabs = [{ key: 'versions', hidden: true }]
    const work = { kind: config.work_kinds[0]!.key, cover: coverOf() }
    expect(tabsOf(factsOf(config, work))).toContain('versions')
    expect(tabsOf(factsOf(config, work, { ...NOTHING_COUNTED }))).not.toContain('versions')
    expect(tabsOf(factsOf(config, work, { ...NOTHING_COUNTED, versions: 1 }))).toContain('versions')
    expect(tabsOfKind(config, work.kind)).not.toContain('versions')
  })

  it('are arranged with the hidden among them, and kept only when changed', () => {
    const config = structuredClone(studio().profile.config)
    const rows = tabsToArrange(config, 'short')
    expect(rows[0]).toEqual({ tab: 'overview', hidden: false })
    expect(rows.map((row) => row.tab)).toEqual(expect.arrayContaining(['scenes', 'build', 'cuts']))
    expect(arrangementOf(rows)).toEqual([])

    const hidden = rows.map((row) => (row.tab === 'cover' ? { ...row, hidden: true } : row))
    const kept = arrangementOf(hidden)
    expect(kept.find((tab) => tab.key === 'cover')).toEqual({ key: 'cover', hidden: true })
    expect(kept.find((tab) => tab.key === 'scenes')).toEqual({ key: 'scenes' })
    expect(kept.some((tab) => tab.key === 'overview')).toBe(false)
    config.work_kinds.find((kind) => kind.key === 'short')!.tabs = kept
    expect(tabsToArrange(config, 'short')).toEqual(hidden)

    const moved = [rows[0]!, rows.at(-1)!, ...rows.slice(1, -1)]
    expect(arrangementOf(moved)[0]!.key).toBe(rows.at(-1)!.tab)
  })
})
