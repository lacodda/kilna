import {
  ArrowRightLeft,
  CalendarClock,
  CalendarOff,
  CalendarPlus,
  CalendarRange,
  CalendarX,
  Check,
  Clapperboard,
  Copy,
  Dot,
  Eye,
  EyeOff,
  FolderInput,
  FolderMinus,
  FolderPlus,
  Hash,
  Lightbulb,
  Link2,
  ListChecks,
  ListOrdered,
  Paperclip,
  PenLine,
  Pin,
  PinOff,
  Plus,
  RefreshCw,
  RotateCcw,
  Scissors,
  Send,
  Sparkles,
  Star,
  Tag,
  Timer,
  Trash2,
  TriangleAlert,
  Wallet,
  Type,
  Redo2,
  Undo2,
  type LucideIcon,
} from 'lucide-react'
import type { JournalEntry } from '@/lib/api/types'

/*
 * How a line of history looks before it is read: a glyph on a tinted tile, and
 * a word for what it is about.
 *
 * The feed is scanned, not read - the owner looks down it for "was that
 * scored?" or "what moved?", and a column of sentences in one weight made him
 * read every one. The mockup gives each line a 26px tile tinted by what
 * happened, in four tones:
 *
 * - `good` - something landed: a score, a release that went out.
 * - `accent` - something was made or asked for: a work, a version, a scene, a
 *   proposal from the assistant.
 * - `warn` - something moved, or asks for a look: a status, a day in the
 *   calendar, a release that is not ready. Every line written as a warning is
 *   warn whatever its action says.
 * - `dim` - something went, was taken back, or was tidied: a deletion, an
 *   undo, a restore, a rename.
 *
 * The glyph is the second channel, for a reader who does not separate the
 * hues, and the word under the sentence names the area in text.
 */

export type JournalTone = 'good' | 'accent' | 'warn' | 'dim'

export interface JournalLook {
  tone: JournalTone
  glyph: LucideIcon
  /** The key of the word for what the line is about, or null when its action
   * names no area the window knows. */
  kind: string | null
}

/**
 * The word for each area, one key per area.
 *
 * Written out rather than built from the prefix, for the reason the trash
 * gives for its kinds: a key spelled at run time is invisible to the compiler
 * and to the locale check, and a new area would show as `journal.kind.x`.
 */
const KIND_KEYS = {
  work: 'journal.kind.work',
  version: 'journal.kind.version',
  score: 'journal.kind.score',
  release: 'journal.kind.release',
  playlist: 'journal.kind.playlist',
  calendar: 'journal.kind.calendar',
  scene: 'journal.kind.scene',
  cut: 'journal.kind.cut',
  link: 'journal.kind.link',
  file: 'journal.kind.file',
  note: 'journal.kind.note',
  comment: 'journal.kind.comment',
  style: 'journal.kind.style',
  collection: 'journal.kind.collection',
  canon: 'journal.kind.canon',
  register: 'journal.kind.register',
  cover: 'journal.kind.cover',
  lab: 'journal.kind.lab',
  conception: 'journal.kind.conception',
  assistant: 'journal.kind.assistant',
  trash: 'journal.kind.trash',
  undo: 'journal.kind.undo',
  mixtape: 'journal.kind.mixtape',
  profile: 'journal.kind.profile',
} as const

type Kind = keyof typeof KIND_KEYS

/**
 * The area an action is about, read from its prefix.
 *
 * The prefix rather than the whole action, as the journal's links read it: a
 * new `score.something` is about a score without anyone coming back here.
 */
const KIND_OF_PREFIX: Readonly<Record<string, Kind>> = {
  work: 'work',
  status: 'work',
  version: 'version',
  score: 'score',
  tier: 'score',
  release: 'release',
  upgrade: 'release',
  playlist: 'playlist',
  layout: 'calendar',
  timeOff: 'calendar',
  workPlan: 'calendar',
  scene: 'scene',
  cut: 'cut',
  link: 'link',
  asset: 'file',
  file: 'file',
  note: 'note',
  comment: 'comment',
  style: 'style',
  collection: 'collection',
  fact: 'canon',
  term: 'register',
  shelf: 'note',
  repeat: 'register',
  idea: 'cover',
  trial: 'lab',
  // A take a generator offered is a file to come (v0.231).
  take: 'file',
  card: 'conception',
  focusNote: 'note',
  proposal: 'assistant',
  assistant: 'assistant',
  trash: 'trash',
  undo: 'undo',
  mixtape: 'mixtape',
  marginNote: 'version',
  profile: 'profile',
}

/**
 * The tone and the glyph of every action the window words.
 *
 * Whole actions rather than verbs: `release.pinned` is a decision and
 * `release.unpinned` the taking of one back, and no rule about suffixes says
 * so. A test holds this table to the locale, so an action given a sentence
 * and no look fails there rather than drawing the generic dot.
 */
const LOOKS: Readonly<Record<string, readonly [JournalTone, LucideIcon]>> = {
  'work.created': ['accent', Plus],
  'work.cloned': ['accent', Copy],
  'work.brought': ['accent', FolderInput],
  'work.renamed': ['dim', Type],
  'work.status': ['warn', RefreshCw],
  'work.restated': ['warn', RefreshCw],
  'work.statusBatch': ['warn', RefreshCw],
  'work.markRaisedBatch': ['accent', Tag],
  'work.markClearedBatch': ['dim', Tag],
  'work.numbered': ['dim', Hash],
  'status.resynced': ['dim', RefreshCw],
  'work.deleted': ['dim', Trash2],
  'work.deletedBatch': ['dim', Trash2],
  'tier.pinned': ['accent', Pin],
  'tier.unpinned': ['dim', PinOff],

  'version.created': ['accent', PenLine],
  'version.deleted': ['dim', Trash2],

  'score.added': ['good', Star],
  'score.deleted': ['dim', Trash2],

  'release.created': ['accent', CalendarPlus],
  'release.scheduled': ['warn', CalendarClock],
  'release.moved': ['warn', CalendarClock],
  'release.redated': ['warn', CalendarClock],
  'release.pinned': ['accent', Pin],
  'release.unpinned': ['dim', PinOff],
  'release.notReady': ['warn', TriangleAlert],
  'release.notReadyTomorrow': ['warn', CalendarClock],
  'release.released': ['good', Send],
  'release.unreleased': ['dim', Undo2],
  'release.deleted': ['dim', Trash2],
  'release.opened': ['good', Eye],
  'release.unlisted': ['dim', Link2],
  'release.closed': ['warn', EyeOff],
  'release.takenDown': ['warn', Trash2],
  'release.unscheduledBatch': ['dim', CalendarX],
  'release.releasedBatch': ['good', Send],
  'release.fieldsBatch': ['dim', ListChecks],
  'release.metaWritten': ['accent', ListChecks],
  'release.recorded': ['good', Link2],
  'release.numbersRecorded': ['dim', Hash],
  'layout.applied': ['warn', CalendarRange],
  'layout.shiftedLater': ['warn', CalendarRange],
  'layout.shiftedEarlier': ['warn', CalendarRange],
  'release.pinnedRange': ['accent', Pin],
  'release.unpinnedRange': ['dim', PinOff],
  'timeOff.created': ['dim', CalendarOff],
  'timeOff.changed': ['dim', CalendarOff],
  'timeOff.deleted': ['dim', CalendarX],
  'mixtape.created': ['accent', Plus],
  'mixtape.changed': ['dim', PenLine],
  'mixtape.deleted': ['dim', Trash2],
  'marginNote.created': ['accent', Plus],
  'marginNote.done': ['good', Check],
  'marginNote.deleted': ['dim', Trash2],
  'upgrade.publicationsRenamed': ['dim', ArrowRightLeft],
  'upgrade.renameOnPlatform': ['warn', TriangleAlert],

  'scene.created': ['accent', Clapperboard],
  'scene.framed': ['accent', Clapperboard],
  'scene.timed': ['dim', Timer],
  'scene.renumbered': ['dim', ListOrdered],
  'scene.deleted': ['dim', Trash2],
  'cut.created': ['accent', Scissors],
  'cut.deleted': ['dim', Trash2],

  'link.created': ['accent', Link2],
  'link.removed': ['dim', Trash2],
  'asset.attached': ['accent', Paperclip],
  'note.promoted': ['accent', Lightbulb],
  'note.deleted': ['dim', Trash2],
  'comment.deleted': ['dim', Trash2],
  'style.deleted': ['dim', Trash2],
  'collection.created': ['accent', Plus],
  'collection.added': ['accent', FolderPlus],
  'collection.removed': ['dim', FolderMinus],
  'collection.deleted': ['dim', Trash2],
  'fact.deleted': ['dim', Trash2],
  'term.deleted': ['dim', Trash2],
  'shelf.deleted': ['dim', Trash2],
  'playlist.deleted': ['dim', Trash2],
  'focusNote.deleted': ['dim', Trash2],
  'idea.deleted': ['dim', Trash2],
  'trial.deleted': ['dim', Trash2],
  'card.deleted': ['dim', Trash2],
  'file.deleted': ['dim', Trash2],

  'proposal.work': ['accent', Sparkles],
  'proposal.version': ['accent', Sparkles],
  'proposal.score': ['accent', Sparkles],
  'proposal.note': ['accent', Sparkles],
  'proposal.freeNote': ['accent', Sparkles],
  'proposal.notes': ['accent', Sparkles],
  'proposal.freeNotes': ['accent', Sparkles],
  'proposal.package': ['accent', Sparkles],
  'proposal.scenes': ['accent', Sparkles],
  'proposal.canon': ['accent', Sparkles],
  'proposal.words': ['accent', Sparkles],
  'proposal.styles': ['accent', Sparkles],
  'workPlan.created': ['accent', CalendarPlus],
  'workPlan.moved': ['accent', CalendarPlus],
  'workPlan.deleted': ['accent', CalendarPlus],
  'workPlan.due': ['warn', CalendarPlus],
  'workPlan.overdue': ['warn', CalendarPlus],
  'proposal.freeCanon': ['accent', Sparkles],
  'proposal.release': ['accent', Sparkles],
  'proposal.coverIdeas': ['accent', Sparkles],
  'proposal.discard': ['accent', Sparkles],
  'proposal.withdrawn': ['dim', Undo2],
  'proposal.withdrawnFree': ['dim', Undo2],
  'proposal.playlists': ['accent', Sparkles],
  'proposal.trials': ['accent', Sparkles],
  'proposal.cards': ['accent', Sparkles],
  'proposal.month': ['accent', Sparkles],
  'proposal.media': ['accent', Sparkles],
  'proposal.batch': ['accent', Sparkles],
  'proposal.short': ['accent', Sparkles],
  'proposal.shortStyle': ['accent', Sparkles],
  'proposal.profile': ['accent', Sparkles],
  'assistant.batchStarted': ['accent', Sparkles],
  'assistant.overBudget': ['warn', Wallet],

  'profile.renewed': ['dim', RefreshCw],

  'take.offered': ['accent', Sparkles],
  'take.offeredOnTrial': ['accent', Sparkles],
  'take.kept': ['accent', Paperclip],
  'take.dismissed': ['dim', Trash2],

  'trash.restored': ['dim', RotateCcw],
  'undo.done': ['dim', Undo2],
  'undo.doneAbout': ['dim', Undo2],
  'undo.again': ['dim', Redo2],
  'undo.againAbout': ['dim', Redo2],
}

/** The actions with a look of their own - for the test that holds the table
 * to the locale. */
export const LOOKED_UP_ACTIONS: readonly string[] = Object.keys(LOOKS)

/**
 * What a line looks like.
 *
 * An action the table does not hold - one a newer backend wrote, or a key
 * nobody worded - is still drawn: a deletion as one, a creation as one, and
 * anything else as a plain dot. A line of history is never left without a
 * mark; a blank tile beside its neighbours would read as broken.
 */
export function journalLook(entry: Pick<JournalEntry, 'action' | 'level'>): JournalLook {
  const prefix = entry.action.split('.')[0] ?? ''
  const kind = Object.hasOwn(KIND_OF_PREFIX, prefix) ? KIND_KEYS[KIND_OF_PREFIX[prefix]!] : null
  // `hasOwn`, as the release glyphs learned: `LOOKS['constructor']` is not
  // undefined, and React would try to draw what it is.
  const [tone, glyph] = Object.hasOwn(LOOKS, entry.action)
    ? LOOKS[entry.action]!
    : fallback(entry.action)
  const warned = entry.level === 'warn'
  return {
    tone: warned ? 'warn' : tone,
    glyph: warned && glyph === Dot ? TriangleAlert : glyph,
    kind,
  }
}

function fallback(action: string): readonly [JournalTone, LucideIcon] {
  const verb = action.split('.').at(-1) ?? ''
  if (verb.startsWith('deleted')) return ['dim', Trash2]
  if (verb === 'created') return ['accent', Plus]
  return ['dim', Dot]
}

/**
 * Whether a line still asks to be looked at: a warning nobody has marked seen.
 *
 * One answer for the dot on the line, the count on the filter and the filter
 * itself, which used to be three copies of one condition.
 */
export function needsALook(entry: Pick<JournalEntry, 'level' | 'read_at'>): boolean {
  return entry.level === 'warn' && entry.read_at === null
}
