import type { LinePick } from '@/lib/api/types'

/**
 * Query keys in one place.
 *
 * Every key starts with a coarse segment (`works`, `calendar`) so a mutation can
 * invalidate a whole area with one prefix rather than naming each query it might
 * have disturbed — the thing the revision counters used to do by hand, and got
 * wrong whenever a new screen forgot to bump.
 */
export const keys = {
  workspace: ['workspace'] as const,
  /** The trigger files of the agents outside the window, and whether each is installed. */
  skillTriggers: ['skillTriggers'] as const,
  /** What kilna ships now beside a profile's entries (ADR 0087): under the
   *  workspace, so a profile saved anywhere asks again. */
  shippedOffers: (profileId: string) => ['workspace', 'shipped', profileId] as const,
  shippedStanding: (profileId: string, collection: string) =>
    ['workspace', 'standing', profileId, collection] as const,
  /** The profile it stands on: this build's, so asked once a window; and
   *  what standing on another would do, which the works have a say in. */
  profileBase: (profileId: string) => ['profileBase', profileId] as const,
  profileBases: (profileId: string) => ['profileBase', profileId, 'choices'] as const,
  /** The shipped entries a profile no longer has (v0.181). */
  shippedDeleted: (profileId: string) => ['workspace', 'deleted', profileId] as const,
  /** The spaces this machine knows, and the one open (ADR 0077). */
  spaces: ['spaces'] as const,
  currentSpace: ['spaces', 'current'] as const,
  /** The types a space can be made of on this machine (ADR 0079). */
  spaceTypes: ['spaceTypes'] as const,
  /** What the open space has otherwise than a type (v1.40). */
  spaceTypeRenewal: (id: string) => ['spaceTypes', 'renewal', id] as const,
  /** The profiles other people made (ADR 0213). */
  profileRegistry: ['profileRegistry'] as const,
  /** One of them read whole; another version of it is another document. */
  registryProfile: (id: string, digest: string) => ['registryProfile', id, digest] as const,

  works: ['works'] as const,
  work: (id: string) => ['works', 'item', id] as const,
  /** Which of two is stronger (v1.39). Under `works`: a score given moves
   *  where the scores put a work, and a text rewritten is another to show. */
  pairs: ['works', 'pairs'] as const,
  nextPair: (kind: string) => ['works', 'pairs', 'next', kind] as const,
  workPlaces: (kind: string) => ['works', 'pairs', 'places', kind] as const,
  /** The old works a month asks for (v1.39), under `works` for the same. */
  calibration: (kind: string, day: string) => ['works', 'calibration', kind, day] as const,
  /** Under `works`: whatever changes a work may change what it shows. */
  shownVibe: (id: string) => ['works', 'vibe', id] as const,
  /** What was made from a work, and where each stands (v0.86). Under the
   *  works' prefix, because a status changing anywhere down the chain is a
   *  work changing; the links, releases and comments refresh it as well. */
  publications: ['works', 'publications'] as const,
  publicationsFor: (workId: string) => ['works', 'publications', workId] as const,

  versions: (workId: string) => ['versions', workId] as const,
  // One prefix over every work's links: a link changes two cards at once.
  links: ['links'] as const,
  linksFor: (workId: string) => ['links', workId] as const,
  scenes: ['scenes'] as const,
  scenesFor: (workId: string) => ['scenes', workId] as const,
  /** The notes a board's scenes point at, per work. */
  sceneNotesFor: (workId: string) => ['scenes', 'notes', workId] as const,
  /** Whether a work has anything to pack. Under the scenes' prefix, because a
   *  board gaining its first scene is what usually changes the answer. */
  scenePackageFor: (workId: string) => ['scenes', 'package', workId] as const,
  // One prefix over every splice: a stretch changes the short's track and the
  // donor's card at the same time, the way a link changes two cards.
  cuts: ['cuts'] as const,
  cutsFor: (workId: string) => ['cuts', workId] as const,
  /** How they stood before: another list with every change of them. */
  cutsBefore: (workId: string) => ['cuts', 'before', workId] as const,
  /** What was cut out of a donor, for its own card. */
  cutsFrom: (sourceId: string) => ['cuts', 'from', sourceId] as const,
  // What the cutter is told to do. Under the same prefix, because a stretch
  // moving changes it and so does a video arriving on the donor.
  shotsFor: (workId: string) => ['cuts', 'shots', workId] as const,
  /** Under `cuts`: a stretch taken anywhere changes what a sibling sees as taken. */
  partsFor: (workId: string) => ['cuts', 'parts', workId] as const,
  /** Under `cuts`: a stretch, a donor's file or a cover changes what a short lacks. */
  shortFor: (workId: string) => ['cuts', 'short', workId] as const,
  shortStyleDefault: ['shortStyleDefault'] as const,
  filesConfigDefault: ['filesConfigDefault'] as const,
  /** What a naming calls the settings' example file, while it is typed. */
  nameExample: (naming: unknown, file: unknown) => ['nameExample', naming, file] as const,
  /** Under the work's folder: a file added or renamed changes the plan. */
  renamePlan: (workId: string) => ['assets', 'folder', workId, 'renamePlan'] as const,
  // The frames of a whole board in one key: the storyboard draws every scene
  // together, and a frame arriving changes the row it lands on and the
  // readiness of that row at the same time.
  sceneFramesFor: (workId: string) => ['sceneFrames', workId] as const,
  version: (id: string) => ['version', id] as const,

  /** Proposals waiting for an answer, as the bell reads them. */
  pendingProposals: ['proposals', 'pending'] as const,
  /** Every space's, and one of them part by part: under the pending ones, so
   *  whatever answers a proposal refreshes them too. */
  proposalQueue: ['proposals', 'pending', 'queue'] as const,
  proposalReview: (space: string, messageId: string) =>
    ['proposals', 'pending', 'review', space, messageId] as const,
  scores: ['scores'] as const,
  scoreHistory: (workId: string) => ['scores', 'history', workId] as const,
  latestScore: (workId: string) => ['scores', 'latest', workId] as const,
  kindVerdicts: (workId: string) => ['scores', 'kinds', workId] as const,
  catalogue: ['catalogue'] as const,
  /** Every work's media, under the catalogue: what refreshes it refreshes this. */
  worksMedia: ['catalogue', 'media'] as const,

  releases: ['releases'] as const,
  releasesForWork: (workId: string) => ['releases', 'work', workId] as const,
  // What one release goes out as. Its own key rather than part of the work's
  // list: the boxes refetch as they are typed into, and pulling the whole
  // list each time would redraw every row around them.
  releaseFields: (releaseId: string) => ['releases', 'fields', releaseId] as const,
  /** What a release would be handed to its plugin as (v0.224). */
  releaseStep: (releaseId: string) => ['releases', 'step', releaseId] as const,
  // The files of one release, under the releases' prefix rather than the
  // work's files: they are not on the work's Files tab, and a release deleted
  // or brought back takes its files with it.
  releaseAssets: (releaseId: string) => ['releases', 'assets', releaseId] as const,
  /** What an answer or an agent proposes a release goes out under, waiting
   *  beside what is written. */
  releaseProposalsFor: (releaseId: string) => ['releases', 'proposals', releaseId] as const,
  calendar: ['calendar'] as const,
  /** The open planned slots of works (v0.138). */
  workPlans: ['calendar', 'plans'] as const,
  /** The days a period would be laid out on (v0.152): under the calendar,
   *  so a booking or a day off changes them. */
  periodPlan: (from: string, months: number) => ['calendar', 'period', from, months] as const,
  releaseQueue: ['releaseQueue'] as const,
  /** The days the calendar is closed. Under the calendar's prefix: closing
   *  a day changes what the month draws and what the layout would plan. */
  timeOff: ['calendar', 'timeOff'] as const,
  /** The player's queues kept under a name (v1.34). */
  mixtapes: ['mixtapes'] as const,
  /** The notes in the margins of every version (v1.38): what is written at one
   *  is read at those that follow it. */
  margin: ['margin'] as const,
  marginOf: (versionId: string) => ['margin', versionId] as const,
  /** What a day holds for a release, or a work, being carried over it. */
  slotPreview: (what: 'release' | 'work', id: string, day: string) =>
    ['slotPreview', what, id, day] as const,
  /** Every day's dry run at once: what closing a day changes. */
  slotPreviews: ['slotPreview'] as const,

  collections: ['collections'] as const,
  /** The space's playlists and what stands in each (v0.251). */
  playlists: ['playlists'] as const,
  /** The releases that can stand in one: under the playlists, which a release
   *  made, moved or thrown away changes as well. */
  playlistReleases: ['playlists', 'releases'] as const,
  /** The ones no playlist by subject holds (v0.252). */
  unsortedReleases: ['playlists', 'unsorted'] as const,
  /** Where they differ from the channel's, under them too: an edit here is a
   *  difference there (v0.253). */
  channelPlaylists: ['playlists', 'channel'] as const,
  /** How the playlists last changed there stood before: the window's own. */
  channelBefore: (plugin: string) => ['channel-before', plugin] as const,
  // One coarse prefix over what a picture's prompt is written from: a
  // cover's concept, the bricks it names, the channel's card, the hero's
  // card, the doors the work goes out through. Each of those writes
  // refreshes it (see `refresh`), rather than each view naming its sources.
  pictures: ['pictures'] as const,
  /** The Cover tab, written for one of the work's shapes - null is the one
   *  the backend picks. */
  coverView: (workId: string, format: string | null) =>
    ['pictures', 'cover', workId, format] as const,
  /** A publication's board of ideas for its cover: its schemes and names
   *  are drawn from the same bricks and cards the cover is. */
  coverBoard: (workId: string) => ['pictures', 'board', workId] as const,
  /** An experiment's board of trials. Under the works' prefix: what a kept
   *  trial becomes is a song's version, and a song's version changed is
   *  what the board shows as the trial's harvest. */
  trialBoard: (workId: string) => ['works', 'trials', workId] as const,
  /** The takes a plugin offered on a work (v0.231). Under the works'
   *  prefix: keeping one changes the work's fields and its finished file. */
  workTakes: (workId: string) => ['works', 'takes', workId] as const,
  /** Every work's checks: what they say follows how the plugin is set. */
  checks: ['works', 'checks'] as const,
  /** What the plugins said of a work before it goes out (v1.40), by the
   *  commands asked. Under the work's own: another file, another text or
   *  another word of its release may be what they looked at. */
  workChecks: (workId: string, asked: unknown) => ['works', 'checks', workId, asked] as const,
  /** The boards of a work's conception (ADR 0065). Under the works' prefix:
   *  a card's place in the order follows the work's own changes. */
  boards: (workId: string) => ['works', 'boards', workId] as const,
  /** The Frame tab: the still, the loop, the scheme. */
  frameView: (workId: string) => ['pictures', 'frame', workId] as const,
  /** A scene's built frame. */
  sceneFrameView: (sceneId: string) => ['pictures', 'scene', sceneId] as const,
  // One key for every work's cover: attaching one changes the catalogue,
  // the card, the calendar and the dashboard at once.
  covers: ['covers'] as const,
  assetsFor: (workId: string) => ['assets', workId] as const,
  /** A work's folder on disk and its files (ADR 0057). Under the assets'
   *  prefix: what refreshes a work's files refreshes the folder beside them,
   *  and a new media folder refreshes every work's at once. */
  folderFor: (workId: string) => ['assets', 'folder', workId] as const,
  /** Under the work's folder: a file freed or brought back changes both. */
  workCloud: (workId: string) => ['assets', 'folder', workId, 'cloud'] as const,
  /** What the cloud holds outside the works' folders (v0.262): under the
   *  assets, so a transfer ending reads it again while it is shown. */
  cloudOutside: ['assets', 'cloudOutside'] as const,
  /** What waits to go to the cloud or come back, in the open space. */
  cloudTransfers: ['cloudTransfers'] as const,
  /** The same, counted, for the title bar (v0.261): under the queue's key,
   *  so whatever reads the queue again reads it again too. */
  cloudStatus: ['cloudTransfers', 'status'] as const,
  /** The large picture of a file only the cloud holds (v0.221): not under
   *  the assets, so a transfer does not ask the cloud for it again. */
  cloudPicture: (path: string) => ['cloudPicture', path] as const,
  /** The storage plugins on this machine. */
  cloudStorages: ['cloudStorages'] as const,
  /** How many files only the cloud set now holds (v1.26). */
  cloudOnlyThere: ['assets', 'cloudOnlyThere'] as const,
  /** What the space's files take, and what its rules would free (v0.201).
   *  Not under the assets: read again on asking, not on every transfer -
   *  reading it reads every work's folder. Not the upkeep's `storage`,
   *  which is what kilna's own files take. */
  fileStorage: ['fileStorage'] as const,
  /** A work's files as one list (v0.189): its records and its folder's
   *  files. Under the work's assets, so what refreshes its records
   *  refreshes the list. */
  filesFor: (workId: string) => ['assets', workId, 'files'] as const,
  folders: ['assets', 'folder'] as const,
  /** A reading for files held twice (v0.190): in one work, or in the whole
   *  space. Not under the assets' prefix - a write to a record must not send
   *  the disk to be read again. */
  duplicates: (workId?: string) => ['duplicates', workId ?? null] as const,
  /** The media folder of the open workspace on this machine. */
  mediaRoot: ['assets', 'mediaRoot'] as const,
  mediaMovePlan: (toRoot: string, templates: string, rest: boolean) =>
    ['assets', 'mediaRoot', 'movePlan', toRoot, templates, rest] as const,
  /** Where the workspace keeps its own files - what a note's `media/<name>`
   *  is read against. */
  mediaDirectory: ['mediaDirectory'] as const,
  notes: ['notes'] as const,
  /** A work's own notes, as its Notes tab lists them. */
  notesFor: (workId: string) => ['notes', workId] as const,
  /** The notes screen's list, under the filter it is read through. */
  notesMatching: (filter: object) => ['notes', 'all', filter] as const,
  /** Every note a scene may point at: the cast, the places, the lore. */
  notesCastable: ['notes', 'castable'] as const,
  /** The works an entry of the library worked in (ADR 0066). Under the
   *  notes, so a card put on a board - which writes an entry - refreshes it. */
  entryWorkedIn: (id: string) => ['notes', 'workedIn', id] as const,
  // One prefix over the inbox, the channels and what waits to be kept:
  // keeping a comment changes all three at once. A work's counter is the
  // card's, under `cardCounts`.
  comments: ['comments'] as const,
  commentChannels: ['comments', 'channels'] as const,
  commentProposals: ['comments', 'proposals'] as const,
  /** The inbox, under the filter it is read through. */
  commentsMatching: (filter: object) => ['comments', 'list', filter] as const,
  commentStateCounts: (filter: object) => ['comments', 'counts', filter] as const,
  /** What the links in one body point at, keyed by the ids they name: two
      bodies naming the same works share the answer. */
  resolvedLinks: (ids: string) => ['links', 'resolved', ids] as const,
  // One coarse prefix over the style dictionary: a brick changes the
  // dictionary screen, the counts beside its types and the picker the
  // constructor opens, and none of the three is worth invalidating alone.
  styles: ['styles'] as const,
  styleBricks: ['styles', 'list'] as const,
  styleCounts: ['styles', 'counts'] as const,
  styleBrick: (id: string) => ['styles', 'item', id] as const,
  /** The dictionary's list, narrowed to a type and a search. */
  styleBricksMatching: (typeKey: string | null, query: string) =>
    ['styles', 'list', typeKey, query] as const,
  /** The ready bricks a prompt may be built from, under a search. */
  readyStyleBricks: (query: string) => ['styles', 'list', 'ready', query] as const,
  styleReferences: (id: string) => ['styles', 'references', id] as const,
  styleShipped: (id: string) => ['styles', 'shipped', id] as const,
  /** The captions a dressing is filled from - they live on the channel's
      card, so the canon's prefix refreshes them too (see `refresh.canon`). */
  styleSlots: ['styles', 'slots'] as const,
  /** The channel's house bricks - named on its card, so the canon's prefix
      refreshes them too. */
  houseStyles: ['styles', 'house'] as const,
  /** The packs the registries offer, and where each stands (v0.131). */
  stylePacks: ['styles', 'packs'] as const,
  /** A text written from picks: under the dictionary's prefix, since a brick
      reworded changes it. */
  /** The phrases the owner's texts say that the dictionary lacks. */
  /** What is read off the texts of a composed role (v1.31): a version as a
   *  line, a line written out, the channel's own phrases. One prefix, because
   *  a version saved or rewritten moves them all. */
  styleLines: ['styles', 'lines'] as const,
  styleLine: (composition: string, versionId: string) =>
    ['styles', 'lines', 'read', composition, versionId] as const,
  textLine: (composition: string, workId: string, text: string) =>
    ['styles', 'lines', 'text', composition, workId, text] as const,
  styledWorks: (composition: string) => ['styles', 'lines', 'works', composition] as const,
  writtenLine: (composition: string, workId: string, picks: readonly LinePick[]) =>
    ['styles', 'lines', 'written', composition, workId, picks] as const,
  channelDna: (composition: string) => ['styles', 'lines', 'dna', composition] as const,
  phrasesFromTexts: (composition: string) => ['styles', 'fromTexts', composition] as const,
  // One coarse prefix over the canon: a fact changes its card, the list's
  // counts, the timeline and where the card appears, and none of them is
  // worth invalidating alone.
  canon: ['canon'] as const,
  /** The list of cards, under the filter it is read through. */
  cardsMatching: (filter: object) => ['canon', 'cards', filter] as const,
  /** The characters, and with `every` whatever a picture can be of (v1.20).
   *  Under the canon: a fact, a picture or a relation changes what a list of
   *  them says. */
  characters: (every: boolean) => ['canon', 'characters', every] as const,
  /** The groups of characters, each with who is in it. */
  characterGroups: ['canon', 'groups'] as const,
  /** Every relation of the canon, for its graph (v0.143). */
  canonLinks: ['canon', 'links'] as const,
  card: (id: string) => ['canon', 'card', id] as const,
  /** The space's rules checked over a subject (v0.151): under the canon, so
   *  a rule written anew is checked anew. */
  quotas: (subject: { work_id?: string; collection_id?: string; month?: string }) =>
    ['canon', 'measured', 'quotas', subject] as const,
  /** What the canon says of the works as they stand (v0.179): the quotas, the
   *  bank's offers, a proposal's checklist. Under the canon, and refreshed by
   *  a write to a work, a release or a collection as well (`refresh`). */
  measured: ['canon', 'measured'] as const,
  /** Under `measured`: what worked is read off the works' fields and their
   *  releases' numbers, as the quotas are. */
  whatWorked: ['canon', 'measured', 'worked'] as const,
  bankOffers: (workId: string, field: string) =>
    ['canon', 'measured', 'bank', workId, field] as const,
  proposalCheck: (messageId: string) => ['canon', 'measured', 'proposal', messageId] as const,
  /** A card read through a task's eyes, as the prompt receives it. */
  cardAsSeen: (id: string, lens: string) => ['canon', 'seen', id, lens] as const,
  canonTimeline: (id: string | null) => ['canon', 'timeline', id] as const,
  /** Proposals for the canon waiting to be kept. Under the proposals' prefix:
   *  the bell's count moves with them. */
  canonProposals: ['proposals', 'canon'] as const,
  canonReview: (messageId: string) => ['proposals', 'canon', 'review', messageId] as const,
  tags: ['tags'] as const,
  // One prefix over the register (ADR 0044): a term changes the counts, the
  // checks of every text on screen and the list at once - and so does a
  // version, since the counts are read off the works' current texts.
  register: ['register'] as const,
  terms: ['register', 'terms'] as const,
  termUses: (id: string) => ['register', 'uses', id] as const,
  termTopics: ['register', 'topics'] as const,
  /** What the register gathered by itself, and one word of it (ADR 0196). */
  gathered: ['register', 'gathered'] as const,
  gatheredCard: (word: string) => ['register', 'gathered', 'card', word] as const,
  termPreview: (word: string, forms: readonly string[]) =>
    ['register', 'preview', word, forms] as const,
  /** A text checked against itself and the register, keyed by the text and
   *  by whether it is sung (ADR 0053). */
  textCheck: (text: string, sung: boolean, workId: string | null, role: string | null) =>
    ['register', 'check', sung, workId, role, text] as const,
  /** The shelves of phrases, each with its phrases (ADR 0064). Under the
   *  notes, so a note written refreshes them. */
  shelves: ['notes', 'shelves'] as const,
  /** Every list of phrases, whatever its filter: what a text, a way of
   *  singing or a shelf changes. */
  linesAll: ['notes', 'lines'] as const,
  /** The phrases under the filter they are read through. */
  lines: (filter: object) => ['notes', 'lines', filter] as const,
  /** What the owner's sung texts already say about singing, proposed. */
  wordsFromTexts: ['register', 'fromTexts'] as const,
  /** A sung text without the singer's marks: the register keeps the ways of
   *  singing it is cleaned by. */
  cleanText: (text: string) => ['register', 'clean', text] as const,
  /** The guard of repeats (ADR 0054), by the day it is read on: every
   *  work's mark, and one song's findings. Under the register's prefix, so a
   *  term, a version and a release all refresh it. */
  repeatMarks: (today: string) => ['register', 'repeats', today] as const,
  workRepeats: (workId: string, today: string) => ['register', 'repeats', today, workId] as const,
  workTags: ['workTags'] as const,
  deletions: ['deletions'] as const,
  /** The originals of pictures written as WebP (v0.260): under the trash's
   *  key, so what refreshes the trash refreshes them. */
  heldOriginals: ['deletions', 'originals'] as const,
  /** The WebP switch and its sweep (v0.260). */
  webp: ['webp'] as const,
  /** What turning the switch on would free: read each time it is asked. */
  webpEstimate: ['webp', 'estimate'] as const,
  search: (query: string) => ['search', query] as const,
  /** The catalogue's own question: which works answer this text. */
  worksMatching: (query: string) => ['worksMatching', query] as const,

  // One coarse prefix over the feed, a work's history and the unread count:
  // every mutation that writes an entry disturbs all three, and none of them is
  // ever worth invalidating alone.
  journal: ['journal'] as const,
  journalFeed: ['journal', 'feed'] as const,
  /** Under `journal`: marking the history seen moves the visit it counts from. */
  sinceVisit: ['journal', 'since'] as const,
  // A work's axis (ADR 0056) is read off its rows as much as off the
  // journal, and every write that moves a row writes an entry too - so it
  // rides the journal's prefix and is refreshed by the same writes.
  timeline: (workId: string) => ['journal', 'timeline', workId] as const,
  /** What of a work can be taken back: every write adds to it. */
  workChanges: (workId: string) => ['journal', 'changes', workId] as const,
  /** What the bell and the menu count (v1.11). Read off what stands, so any
   *  write may move them: under the journal's prefix. */
  notices: ['journal', 'notices'] as const,
  /** kilna with its window closed: the tray, the start with the system. */
  background: ['background'] as const,
  /** The Telegram bot, as the settings show it. */
  telegram: ['telegram'] as const,
  /** Whether a space's pinned comments go up by themselves. */
  pinsByThemselves: (executable: string) => ['background', 'pins', executable] as const,
  /** The newer releases found: under the notices, which come with them. */
  updates: ['journal', 'notices', 'updates'] as const,
  /** Which line of kilna's this machine follows (v1.38). */
  updateChannel: ['updateChannel'] as const,
  /** The newer kilna as the network has it (v1.28): asked on opening it. */
  newKilna: ['newKilna'] as const,
  /** The sources of notices the person silenced. */
  quietedNotices: ['quietedNotices'] as const,
  // The numbers beside a card's tabs, under the journal's prefix on purpose.
  // Each counts rows that only a write makes or takes away, every write is an
  // entry (ADR 0033), and every write refreshes the journal - so the counters
  // are refreshed with every write the card makes, from any tab, without a
  // list of which writes move which number. One cheap query refetched too
  // often is cheaper than a count left stale by the list that forgot it.
  cardCounts: (workId: string) => ['journal', 'counts', workId] as const,
  /** What the works of each kind hold, form by form (v1.40). */
  formsHeld: ['journal', 'forms'] as const,

  // One coarse prefix over every chat list: a finished run moves captions and
  // prices in the card's list and the drawer's alike.
  allChats: ['chats'] as const,
  chats: (workId?: string) => ['chats', workId ?? null] as const,
  transcript: (chatId: string) => ['transcript', chatId] as const,
  // Every transcript: a proposal applied marks its message, whichever chat
  // it is in, and the component that applied it need not know the chat.
  transcripts: ['transcript'] as const,
  runs: (chatId: string) => ['runs', chatId] as const,
  activeRuns: ['runs', 'active'] as const,
  activeTasks: ['runs', 'tasks'] as const,
  /** When each running task began (v0.163), under the runs' prefix. */
  activeTaskTimes: ['runs', 'times'] as const,
  taskQueue: ['runs', 'queue'] as const,
  /** What an action's runs came to (v1.39), under the runs' prefix. */
  actionCosts: (action: string) => ['runs', 'costs', action] as const,
  /** The armed receiver: which work waits for which file (v0.156). */
  armedReceiver: ['receiver', 'armed'] as const,
  /** What each plugin's service was spent this month (v0.158). */
  pluginQuotas: ['plugins', 'quotas'] as const,
  /** How the receiver works on this machine. */
  receiverSettings: ['receiver', 'settings'] as const,
  /** An assistant's answers about the files of a batch being sorted
   *  (v0.177), under the receiver's corner. */
  matcherAnswers: (paths: readonly string[]) => ['receiver', 'answers', ...paths] as const,
  // How busy the application is, and what the runs have cost (v0.107): under
  // 'runs', since a run starting or ending is what moves both.
  activity: ['runs', 'activity'] as const,
  /** The batches going (v0.178), under the runs' prefix: a run ending
   *  moves them. */
  batches: ['runs', 'batches'] as const,
  spend: ['runs', 'spend'] as const,
  waitingChats: ['chats', 'waiting'] as const,
  // Under the chats' prefix: a chat deleted takes its starred answers with it.
  allStarred: ['chats', 'starred'] as const,
  starred: (workId?: string) => ['chats', 'starred', workId ?? null] as const,
  assistantStatus: ['assistantStatus'] as const,
  assistantSettings: ['assistantSettings'] as const,
  /** What a question typed in the panel can take with it (v1.39). Under the
   *  work it is about: a text rewritten is another text to send. */
  questionSight: (workId?: string, versionId?: string) =>
    workId === undefined
      ? (['questionSight'] as const)
      : (['works', 'item', workId, 'question', versionId ?? null] as const),
  runSightAll: ['runSight'] as const,
  runSight: (workId: string) => ['runSight', workId] as const,
  // Under the waiting proposals: whatever answers one of those answers these.
  waitingScores: (workId: string) => ['proposals', 'pending', 'scores', workId] as const,

  // One coarse prefix over the focus board: a dismissal changes what the
  // findings half shows, a note changes the other, and the board reads both.
  focus: ['focus'] as const,
  dismissals: ['focus', 'dismissals'] as const,
  focusNotes: ['focus', 'notes'] as const,

  plugins: ['plugins'] as const,
  buildSources: (workId: string) => ['plugins', 'build', workId] as const,
  trackLength: (path: string) => ['plugins', 'trackLength', path] as const,
  buildEndings: ['buildEndings'] as const,
  /** The tools a skill's method may name: fixed for a build. */
  methodEntities: ['methodEntities'] as const,
  pluginsFolder: ['pluginsFolder'] as const,

  // Facts about this machine's install, asked once per screen that shows them.
  workspacePath: ['workspacePath'] as const,
  logPath: ['logPath'] as const,
  // Looking after the open space (v0.114).
  /** The space's copies, on the disk and in its cloud (v0.222). */
  spaceCopies: ['spaceCopies'] as const,
  /** The same, with the cloud asked again. */
  spaceCopiesListed: ['spaceCopies', 'listed'] as const,
  storage: ['storage'] as const,
  /** The last examination of the space: asked for by a press, or by a
   *  restore that left the files and the records apart (v0.220). */
  examination: ['examination'] as const,
  historyKeeping: ['historyKeeping'] as const,
  mcpRegistration: ['mcpRegistration'] as const,
  /** What bringing works in would do, by what was handed over. Never
   *  refreshed by a write of its own: the dialog asks again when it opens. */
  intake: (request: unknown) => ['intake', request] as const,
  /** Whose each row a plugin found is, by the rows and what a new work
   *  becomes (v1.40). */
  finds: (found: unknown, kind: string | null) => ['finds', kind, found] as const,
  /** What a task would send, composed against what the person has picked. */
  taskPreview: (parts: readonly unknown[]) => ['task-preview', ...parts] as const,
} as const
