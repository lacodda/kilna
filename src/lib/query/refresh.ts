import type { QueryKey } from '@tanstack/react-query'
import { keys } from '@/lib/query/keys'

/**
 * What a write disturbs, by what it wrote.
 *
 * Each list names the query areas that read the kind of row a write changes,
 * so a mutation says what it changed - `refresh: refresh.note` - rather than
 * which screens happen to show it today. Until v0.77 twenty-nine mutations
 * kept a list of their own, and a screen added later was in some of them.
 *
 * The journal is not here: every write a person makes is in the log (ADR
 * 0033) and may add a line to the feed, so `useAppMutation` refreshes it after
 * every write, whatever the list.
 */
export const refresh = {
  /** A work's fields, stage, star, tags or tier: the lists that show works. */
  work: [keys.works, keys.catalogue, keys.pictures] as readonly QueryKey[],
  /** A work's own words - its title and its fields: the lists that show
   *  them, the register, which reads the title and the fields marked for it,
   *  what is measured of them, the quotas and the bank, and the shorts: one
   *  letters the title of its song, and keeps its variant in its fields. */
  words: [
    keys.works,
    keys.catalogue,
    keys.playlists,
    keys.pictures,
    keys.register,
    keys.measured,
    keys.cuts,
  ] as readonly QueryKey[],
  /** A work's finished file or its number (ADR 0070): the work, its folder,
   *  and every shot list - a short cut from it hands its file to a cutter. */
  finishedFile: (workId: string): readonly QueryKey[] => [
    keys.work(workId),
    keys.folderFor(workId),
    keys.filesFor(workId),
    keys.cuts,
  ],
  /** A file taken into a work (v0.156): the work and the lists that show
   *  it, its files and its folder, its finished file, and every cover - a
   *  picture taken in may be its cover now. */
  taken: (workId: string): readonly QueryKey[] => [
    keys.works,
    keys.catalogue,
    keys.pictures,
    keys.work(workId),
    keys.assetsFor(workId),
    keys.folderFor(workId),
    keys.covers,
    keys.cardCounts(workId),
  ],
  /** A work made or gone: everything that counts or places works. */
  works: [
    keys.works,
    keys.catalogue,
    keys.playlists,
    keys.workspace,
    keys.calendar,
    keys.register,
    keys.measured,
  ] as readonly QueryKey[],
  /** A version of one work: its list, the work that points at its current
   *  one, and the calendar - a release's readiness asks for a draft, and the
   *  catalogue's Ready column and the calendar's chips read it from there. */
  version: (workId: string): readonly QueryKey[] => [
    keys.versions(workId),
    keys.work(workId),
    keys.works,
    keys.calendar,
    keys.register,
    keys.measured,
    // A phrase says how many works say it now.
    keys.linesAll,
    // A note in the margin stands at its lines, which have just moved.
    keys.margin,
    // A style saved is what the channel sounds like, and what the editor reads.
    keys.styleLines,
  ],
  /** A score: every screen that ranks or tiers works, and the calendar, whose
   *  readiness asks for a score. */
  score: (workId: string): readonly QueryKey[] => [
    keys.scores,
    keys.work(workId),
    keys.works,
    keys.catalogue,
    keys.calendar,
  ],
  /** A release: the calendar and the queue, and every work list - the
   *  release is a fact the status of its work, and of the song it was made
   *  from, is derived from (v0.86). */
  release: [
    keys.releases,
    keys.calendar,
    keys.releaseQueue,
    keys.catalogue,
    keys.works,
    keys.pictures,
    keys.playlists,
    // The guard of repeats reads the days songs go out (ADR 0054), and a
    // bank's item rests from them.
    keys.register,
    keys.measured,
    // A short's variant goes round by the day it goes out.
    keys.cuts,
  ] as readonly QueryKey[],
  /** Closed days: the month that draws them, and what a day says under a
   *  carried release. The calendar's prefix holds both. */
  timeOff: [keys.timeOff, keys.slotPreviews] as readonly QueryKey[],
  /** A collection, or what it holds: the collections, and every list that
   *  says which collection a work is in - the catalogue's rows, a card's
   *  header. The guard and the quotas of a month too (v0.179): a work with
   *  no day stands in the month of its collection. */
  collection: [
    keys.collections,
    keys.catalogue,
    keys.works,
    keys.register,
    keys.measured,
  ] as readonly QueryKey[],
  /** A playlist, or what stands in it: the playlists, the field of them on
   *  every release and whether it is ready (ADR 0146), and the canon, which
   *  lists them and counts them by its rules. */
  playlist: [keys.playlists, keys.releases, keys.calendar, keys.canon] as readonly QueryKey[],
  /** A period laid out (v0.152): the collections it made, the drafts in
   *  every list, their slots on the calendar, the guard that reads them. */
  period: [
    keys.collections,
    keys.catalogue,
    keys.works,
    keys.calendar,
    keys.register,
    keys.measured,
  ] as readonly QueryKey[],
  /** A note, a phrase or a shelf: every list of them - the phrases and the
   *  shelves are under the notes - and the tags they carry. */
  note: [keys.notes, keys.tags] as readonly QueryKey[],
  /** A term of the register: the list, its works, every text checked against
   *  it, and the phrases, which say how their words are sung. */
  term: [keys.register, keys.linesAll] as readonly QueryKey[],
  comment: [keys.comments, keys.publications] as readonly QueryKey[],
  /** A comment or a reply kept from an answer: the inbox and the proposal it was. */
  keptComment: [keys.comments, keys.pendingProposals, keys.transcripts] as readonly QueryKey[],
  scene: [keys.scenes, keys.pictures] as readonly QueryKey[],
  cut: [keys.cuts] as readonly QueryKey[],
  link: [keys.links, keys.works] as readonly QueryKey[],
  /** A brick: the dictionary, and every text read against it (v0.94) - a
   *  phrase kept or reworded changes what a style prompt is marked with. */
  style: [keys.styles, keys.pictures, ['register', 'check']] as readonly QueryKey[],
  /** The canon: a card's facts, relations, pictures or description. The
   *  notes too - a card is a note - and the search, which finds facts. */
  canon: [
    keys.canon,
    keys.notes,
    ['search'],
    keys.styleSlots,
    keys.houseStyles,
    keys.pictures,
  ] as readonly QueryKey[],
  focus: [keys.focus] as readonly QueryKey[],
  /** The profile: the space's words, and the look its shorts are built in. */
  profile: [keys.workspace, keys.cuts] as readonly QueryKey[],
  /** The profile stood on another base (v1.40): its words, the base itself,
   *  and the bricks the new one ships. */
  profileBase: [
    keys.workspace,
    keys.cuts,
    keys.styles,
    keys.spaces,
    ['profileBase'],
  ] as readonly QueryKey[],
  /** A type of space renewed: the list, how the open profile stands to it,
   *  and which of the registry's profiles are held. */
  spaceTypes: [keys.spaceTypes, keys.profileRegistry, ['profileBase']] as readonly QueryKey[],
}
