import type { CardCounts, ProfileConfig, Work } from '@/lib/api/types'
import { conceptionOf } from '@/lib/conception'
import { canBeCut } from '@/lib/cuts'
import { vocabularyOf } from '@/lib/useProfile'
import { coverHoldsAnything } from '@/features/work/tabs/cover/useCoverEdit'
import { fromSession, keepForSession } from '@/lib/sessionStore'

/**
 * The card's tabs, in the order the mockup puts them.
 *
 * One list, read by the tab bar, the router, the card that draws the body,
 * and the setting that picks where a card opens. Until v0.77 four places kept
 * a piece of it each - the list here, which tabs lay out two columns in the
 * card, which ones a kind may lack in the bar and in the card, which ones a
 * card may open on in the settings - and a tab added to one could be missing
 * from the next. What each tab draws is `TabBody`, a table the compiler holds
 * to this list.
 *
 * The cover and the frame stand between the storyboard and the splice since
 * v0.86: what a publication looks like is written after its board and before
 * it is cut and sent out. An experiment's trials stand beside its brief
 * (v0.95): the board is where it is worked. The conception stands first after
 * the overview (v0.99, ADR 0065): a work is prepared before it is written, and
 * the notes attached to it - the Notes tab until then - are part of that.
 */
export const TABS = [
  'overview',
  'conception',
  'versions',
  'trials',
  'scenes',
  'cover',
  'frame',
  'build',
  'cuts',
  'score',
  'files',
  'links',
  'comments',
  'assistant',
  'history',
] as const

export type Tab = (typeof TABS)[number]

/**
 * What decides whether a work's tabs exist: what its kind names, and what
 * the work already holds.
 *
 * Both, because either alone strands something. The kind says what a work of
 * it is made of - a song has lyrics and axes but no doors (ADR 0047), an audio
 * release a cover and a frame but no storyboard. The rows say what was
 * written: a work whose kind was changed, or a profile that dropped a list,
 * keeps what it had, and a tab that hid them would hide data nobody can reach
 * any other way. So a tab exists when the kind names what it is for **or**
 * the work holds rows only that tab shows.
 */
export interface CardFacts {
  /** What the work's kind names. */
  names: {
    /** Version roles: lyrics, a plot. */
    roles: boolean
    /** Axes it is scored on. */
    axes: boolean
    /** Kinds of shot or prompt blocks for a board. */
    storyboard: boolean
    /** Kinds of release - whether it goes out itself (`hasDoors`). */
    doors: boolean
    /** The parts its cover prompt is written in. */
    cover: boolean
    /** A still and a loop it plays under (v0.86). */
    frame: boolean
    /** A folder on disk its files are found in (v0.93, ADR 0057). */
    folder: boolean
    /** A board of trials: the kind is a lab (v0.95, ADR 0061). */
    lab: boolean
    /** A conception: a brief, an idea and boards the work is prepared on
        (v0.99, ADR 0065). */
    conception: boolean
    /** A part of a longer work: a short, built under the space's short
        style (v0.168). */
    excerpt: boolean
  }
  /** What the work holds, whatever its kind says now. */
  holds: {
    versions: boolean
    scores: boolean
    scenes: boolean
    files: boolean
    /** Trials on a board, whatever the kind says now. */
    trials: boolean
    /** Any block of a cover prompt with words in it. */
    cover: boolean
    /** Notes attached to it, or cards on a board of its conception: what
        the Conception tab lists, whatever the kind says now. */
    conception: boolean
    /** A work it was made from, or one made from it. */
    links: boolean
    /** Stretches, a donor to take them from, or stretches taken from it
        (`canBeCut`). A donor counts only for a work cut from pictures - a
        kind with a storyboard: an audio release is made from its song
        whole, under one frame, and has nothing to splice. */
    splice: boolean
  }
  /** The simple-video plugin is installed and on (v0.149): a work that goes
      out itself can be built into a video. */
  renderer?: boolean
}

/** Whether a tab exists for these facts; `null` for a tab every work has. */
type Rule = ((facts: CardFacts) => boolean) | null

// Every tab is held by the card since v0.78: none is a page that scrolls
// whole, so there is no rule for it here any more - each lays itself out on
// `components/ui/frame`.
const RULES: Readonly<Record<Tab, Rule>> = {
  overview: null,
  // A kind prepared on a conception has the tab; another has it only while
  // the work holds what the tab lists - a note attached before v0.117, when
  // every card had one (FR-13). A clip is not prepared, it is made on its
  // board, and an empty tab named for something it has not got was the first
  // tab after the overview on every one of them.
  conception: ({ names, holds }) => names.conception || holds.conception,
  versions: ({ names, holds }) => names.roles || holds.versions,
  trials: ({ names, holds }) => names.lab || holds.trials,
  scenes: ({ names, holds }) => names.storyboard || holds.scenes,
  cover: ({ names, holds }) => names.cover || holds.cover,
  // Nothing is held here that another kind could strand: the backend refuses
  // a frame on a kind without one (`work.noFrame`).
  frame: ({ names }) => names.frame,
  // A simple video is built for a work that goes out itself, by the plugin
  // that renders one (v0.149, FR-15). A short is built under the space's
  // short style (v0.168), and its tab is there whatever is installed: it is
  // where the short says what it lacks, the builder among it.
  build: ({ names, renderer }) => names.doors && (names.excerpt || renderer === true),
  cuts: ({ holds }) => holds.splice,
  score: ({ names, holds }) => names.axes || holds.scores,
  // A work's files are its cover, what its releases go out with, and what
  // lies in its folder on disk - which a song has too (v0.93), though it
  // goes out only as what is made from it.
  files: ({ names, holds }) => names.doors || names.folder || holds.files,
  // An experiment is made from nothing and nothing is made from it until a
  // trial is harvested: its Links tab appears with the first link (FR-13).
  links: ({ names, holds }) => !names.lab || holds.links,
  // What the audience says is said under what goes out. A song and an
  // experiment do not go out themselves (ADR 0047), so they have no comments,
  // no tab and no address for one (FR-19 19.5); a clip's comments are on the
  // clip, and all of them on the Comments screen.
  comments: ({ names }) => names.doors,
  assistant: null,
  history: null,
}

/**
 * The tab a card opens on when neither the URL nor the work's kind says.
 *
 * The mockup opens on its Lyrics tab. Here a card opens on Overview: since
 * v0.82 it is the board that says where the work stands - its score, its
 * stage, its text, its fields edited in place - and each widget leads to the
 * tab that owns it. The title is renamed in the header (since v0.80).
 */
export const DEFAULT_TAB: Tab = 'overview'

/**
 * The tab a work opens on when the URL names none: the one its kind names
 * (`open_on`, v0.90.1), or the overview.
 *
 * Per kind, because a song is lived in through its text and a short is made
 * on its board - one tab for every card sent the owner through a click on
 * every song or on every short. On the profile, beside the catalogue's
 * columns by kind, rather than on the machine where one tab for all of them
 * was kept until now. A word this build does not know opens the overview; a
 * tab the work has not got is corrected by the card, by the rule the bar
 * hides it.
 */
export function openingTab(config: ProfileConfig, kind: string): Tab {
  const named = config.work_kinds.find((entry) => entry.key === kind)?.open_on ?? undefined
  return isTab(named) ? named : DEFAULT_TAB
}

/**
 * Where a work just made is opened (v0.204): in the editor of its first
 * version where its kind writes versions, on the tab its kind names where it
 * names one - never on the one the last work of its kind was left on. A song
 * made after looking at another's files opened on Files, or on the
 * Overview's skeleton, one more press from the text it was made to hold:
 * adding a work is the start of writing it. A lane with nothing in it draws
 * the form for its first version, so the Versions tab is the editor.
 */
export function madeTab(config: ProfileConfig, kind: string): Tab {
  const named = config.work_kinds.find((entry) => entry.key === kind)?.open_on ?? undefined
  if (isTab(named)) return named
  return namesOf(config, kind).roles ? 'versions' : DEFAULT_TAB
}

/** The address of a work just made: its id, on the tab `madeTab` says. */
export function madePath(config: ProfileConfig, work: Pick<Work, 'id' | 'kind'>): string {
  return `/works/${work.id}/${madeTab(config, work.kind)}`
}

/**
 * The tab a work opens on when its address names none (v0.196): the one the
 * last work of its kind was left on this session, else the one its kind
 * names. Opening song after song on Files - from the catalogue, the search,
 * the calendar's queue, the next work in a list - stays on Files; a link that
 * names a tab still opens that tab, and is remembered in its turn.
 */
export function rememberedTab(kind: string): Tab | undefined {
  return fromSession(`card.tab.${kind}`, isTabValue)
}

/** Keeps the tab a work of `kind` is on, for the next one to open on. */
export function rememberTab(kind: string, tab: Tab): void {
  keepForSession(`card.tab.${kind}`, tab)
}

const isTabValue = (value: unknown): value is Tab => typeof value === 'string' && isTab(value)

export function isTab(value: string | undefined): value is Tab {
  return value !== undefined && (TABS as readonly string[]).includes(value)
}

/** The tabs this work draws, in order. */
export function tabsOf(facts: CardFacts): Tab[] {
  return TABS.filter((tab) => {
    const rule = RULES[tab]
    return rule === null || rule(facts)
  })
}

/** A card with nothing counted yet: what its tab bar is drawn from before
 *  `card_counts` answers, so a tab appears when its rows are known to be there
 *  rather than disappearing when they are known not to be. */
export const NOTHING_COUNTED: CardCounts = {
  versions: 0,
  scores: 0,
  releases: 0,
  files: 0,
  sources: 0,
  derived: 0,
  notes: 0,
  comments: 0,
  comments_waiting: 0,
  scenes: 0,
  cuts: 0,
  cut_from: 0,
  history: 0,
  trials: 0,
  cards: 0,
}

/**
 * The facts of one work: its kind's vocabulary, its cover, and its counts.
 *
 * `counts` left out means they have not loaded, and every row is then taken
 * as held: an address naming a tab is trusted until the counts can say the
 * tab is not there, rather than bounced to the overview and lost on the way.
 * The bar is drawn from what is known (`NOTHING_COUNTED` until then).
 */
export function factsOf(
  config: ProfileConfig,
  work: Pick<Work, 'kind' | 'cover'>,
  counts?: CardCounts,
  renderer = false,
): CardFacts {
  const vocabulary = vocabularyOf(config, work.kind)
  const known = counts !== undefined
  return {
    renderer,
    names: namesOf(config, work.kind),
    holds: {
      versions: !known || counts.versions > 0,
      scores: !known || counts.scores > 0,
      scenes: !known || counts.scenes > 0,
      files: !known || counts.files > 0,
      trials: !known || counts.trials > 0,
      conception: !known || counts.notes + counts.cards > 0,
      links: !known || counts.sources + counts.derived > 0,
      // Read off the work itself, which is already here.
      cover: coverHoldsAnything(work.cover),
      splice:
        !known ||
        canBeCut(
          counts.cuts,
          vocabulary.shot_types.length > 0 || vocabulary.scene_blocks.length > 0
            ? counts.sources
            : 0,
          counts.cut_from,
        ),
    },
  }
}

/** What a kind names, read off its vocabulary. */
function namesOf(config: ProfileConfig, kind: string): CardFacts['names'] {
  const vocabulary = vocabularyOf(config, kind)
  return {
    roles: vocabulary.version_roles.length > 0,
    axes: vocabulary.axes.length > 0,
    storyboard: vocabulary.shot_types.length > 0 || vocabulary.scene_blocks.length > 0,
    doors: vocabulary.release_kinds.length > 0,
    cover: vocabulary.cover,
    frame: vocabulary.frame,
    folder: (config.work_kinds.find((entry) => entry.key === kind)?.folder ?? null) !== null,
    lab: (config.work_kinds.find((entry) => entry.key === kind)?.lab ?? null) !== null,
    conception: conceptionOf(config, kind) !== undefined,
    excerpt: config.work_kinds.find((entry) => entry.key === kind)?.excerpt === true,
  }
}

/**
 * The tabs every work of a kind draws, by what the kind names alone: what a
 * person may make the kind's works open on (Settings -> The work card).
 *
 * Not what one work holds - a splice exists only for a work cut from
 * something, and a song whose kind lost its roles keeps its Versions tab only
 * while it holds versions - so a choice offered here is a tab each new work
 * of the kind has. The board, the cover and the frame are offered where the
 * kind has them: a short is made on its board, and opening it there is the
 * habit the choice is for.
 */
export function tabsOfKind(config: ProfileConfig, kind: string): Tab[] {
  return tabsOf({
    names: namesOf(config, kind),
    holds: {
      versions: false,
      scores: false,
      scenes: false,
      files: false,
      trials: false,
      conception: false,
      links: false,
      cover: false,
      splice: false,
    },
  })
}

/** The number beside a tab. */
export interface TabCount {
  value: number
  /** Something here waits for the person - a comment with no answer yet -
      and the number says how many of those rather than how many in all. */
  waiting: boolean
}

/**
 * The number beside each tab, from the card's one answer (`card_counts`).
 *
 * A tab with nothing in it has none: a row of zeros reads as a row of
 * warnings. The overview and the assistant count nothing - one is the work
 * itself, the other a conversation - so they never have one. The comments'
 * number is what still waits when anything does, and the total otherwise:
 * what the audience said is about the work whichever tab is open, and what
 * waits for an answer is worth a mark.
 */
export function tabCounts(counts: CardCounts): Partial<Record<Tab, TabCount>> {
  const plain: Partial<Record<Tab, number>> = {
    versions: counts.versions,
    trials: counts.trials,
    scenes: counts.scenes,
    cuts: counts.cuts,
    score: counts.scores,
    files: counts.files,
    // Made either way: "Links 2" is how a song shows it has clips without
    // anyone opening the tab.
    links: counts.sources + counts.derived,
    // What the tab lists: the notes attached and the cards on its boards.
    conception: counts.notes + counts.cards,
    history: counts.history,
  }
  const shown: Partial<Record<Tab, TabCount>> = {}
  for (const [tab, value] of Object.entries(plain) as [Tab, number][]) {
    if (value > 0) shown[tab] = { value, waiting: false }
  }
  if (counts.comments_waiting > 0) {
    shown.comments = { value: counts.comments_waiting, waiting: true }
  } else if (counts.comments > 0) {
    shown.comments = { value: counts.comments, waiting: false }
  }
  return shown
}
