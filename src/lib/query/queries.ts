import { planPeriod, workPlans } from '@/lib/api/workPlans'
import { stylePacks } from '@/lib/api/packs'
import { keepPreviousData, queryOptions } from '@tanstack/react-query'
import i18n from '@/i18n'
import { whatWorked } from '@/lib/api/analytics'
import { listReleaseAssets, listWorkAssets, listCovers } from '@/lib/api/assets'
import {
  cloudOutsideWorks,
  cloudPicture,
  cloudOnlyThere,
  cloudStorages,
  cloudTransfers,
  cloudStatus,
  storageSummary,
  workCloud,
} from '@/lib/api/cloud'
import {
  filesConfigDefault,
  mediaDirectory,
  mediaMovePlan,
  mediaRoot,
  renamePlan,
  workFiles,
  workFolder,
} from '@/lib/api/folders'
import {
  activeRuns,
  activeTasks,
  assistantSpend,
  actionCosts,
  assistantSettings,
  assistantStatus,
  questionSight,
  runSight,
  waitingScores,
  getTranscript,
  listChatSummaries,
  listRuns,
  pendingProposals,
  proposalQueue,
  reviewProposal,
  previewTask,
  starredAnswers,
  taskQueue,
  waitingChats,
} from '@/lib/api/assistant'
import {
  bankOffers,
  canonLinks,
  canonTimeline,
  checkProposal,
  checkQuotas,
  cardAsSeen,
  listCards,
  pendingCanonProposals,
  previewCardTask,
  readCard,
  reviewCanonProposal,
} from '@/lib/api/canon'
import { listCollections } from '@/lib/api/collections'
import {
  listChannelPlaylists,
  listPlaylistReleases,
  listPlaylists,
  listUnsortedReleases,
} from '@/lib/api/playlists'
import {
  commentChannels,
  commentStateCounts,
  listComments,
  pendingCommentProposals,
  previewCommentTask,
} from '@/lib/api/comments'
import {
  cutParts,
  cutShotList,
  listCuts,
  listCutsFrom,
  shortStyleDefault,
  shortView,
  cutsBefore,
} from '@/lib/api/cuts'
import { workChanges } from '@/lib/api/undo'
import { surveyFinds } from '@/lib/api/finds'
import { workChecks } from '@/lib/api/checks'
import { canExportPackage, logPath, surveyIntake, workspacePath } from '@/lib/api/data'
import { dismissedFindings, listFocusNotes } from '@/lib/api/focus'
import {
  examineWorkspace,
  historyKeeping,
  spaceCopies,
  spaceCopiesListed,
  storageReport,
} from '@/lib/api/upkeep'
import { listJournal, sinceVisit } from '@/lib/api/journal'
import { backgroundSettings, pinsByThemselves } from '@/lib/api/background'
import { listUpdates, newKilna, updateChannel } from '@/lib/api/diagnostics'
import { listNotices, quietedNotices } from '@/lib/api/notices'
import { listLinks, listPublications, resolveLinks } from '@/lib/api/links'
import { listCharacters, listGroups } from '@/lib/api/characters'
import { listLines, listNotes, listShelves, listTags } from '@/lib/api/notes'
import {
  checkText,
  gatheredCard,
  gatheredWords,
  listTerms,
  listTermTopics,
  previewTerm,
  repeatMarks,
  termUses,
  cleanText,
  wordsFromTexts,
  workRepeats,
} from '@/lib/api/register'
import {
  buildEndings,
  buildSources,
  listPlugins,
  pluginsFolder,
  trackLength,
} from '@/lib/api/plugins'
import {
  calendar,
  previewLanding,
  releaseFields,
  releaseProposals,
  releaseQueue,
  releasesForWork,
  type Landing,
} from '@/lib/api/releases'
import { listMarginNotes } from '@/lib/api/margin'
import { listMixtapes } from '@/lib/api/mixtapes'
import { listTimeOff } from '@/lib/api/timeOff'
import { listSceneFrames, listSceneNotes, listScenes, sceneFrameView } from '@/lib/api/scenes'
import { kindVerdicts, latestScore, scoreHistory } from '@/lib/api/scores'
import { search, worksMatching } from '@/lib/api/search'
import {
  listStyleBricks,
  previewStyleTask,
  styleBrickCounts,
  styleBrickReferences,
  styleBrickShipped,
  styleSlotValues,
  houseStyles,
  channelDna,
  readStyleLine,
  readTextLine,
  styledWorks,
  writeStyleLine,
  phrasesFromTexts,
} from '@/lib/api/styles'
import { coverBoard } from '@/lib/api/ideas'
import { trialBoard } from '@/lib/api/trials'
import { workBoards } from '@/lib/api/boards'
import { listDeletions } from '@/lib/api/trash'
import { heldOriginals, picturesEstimate, picturesState } from '@/lib/api/pictures'
import type {
  CardFilter,
  CheckAsked,
  CommentFilter,
  MediaMoveRequest,
  IntakeRequest,
  Lens,
  LinePick,
  NoteFilter,
  PluginFound,
  QuotaSubject,
  TaskAbout,
} from '@/lib/api/types'
import { getVersion, listVersions } from '@/lib/api/versions'
import { nextPair, scoreCalibration, workPlaces } from '@/lib/api/pairs'
import {
  cardCounts,
  formsHeld,
  catalogue,
  shownVibe,
  coverView,
  frameView,
  getWork,
  listWorks,
  workTags,
  workTimeline,
  worksMedia,
} from '@/lib/api/works'
import { armedReceiver, receiverSettings } from '@/lib/api/receiver'
import { pluginQuotas, workTakes } from '@/lib/api/plugins'
import {
  getWorkspace,
  mcpRegistration,
  methodEntities,
  profileBase,
  profileBases,
  shippedDeleted,
  shippedOffers,
  shippedStanding,
  skillTriggers,
} from '@/lib/api/workspace'
import { currentSpace, listSpaceTypes, listSpaces, spaceTypeRenewal } from '@/lib/api/spaces'
import { telegramState } from '@/lib/api/telegram'
import { profileRegistry, registryProfile } from '@/lib/api/profiles'
import { activity, batches } from '@/lib/api/shell'
import { keys } from '@/lib/query/keys'

/**
 * Every question the window asks the backend, with the key its answer is kept
 * under.
 *
 * A key and the function that answers it are one thing: written apart at
 * each call, the same list was read under two keys (`[...keys.links, id]`
 * beside `keys.linksFor(id)`), and a key could be invalidated while the query
 * that mattered sat under another. A screen asks `useQuery(queries.work(id))`,
 * and adds only what is its own - `enabled`, `select`, a refetch interval.
 */
export const queries = {
  workspace: () => queryOptions({ queryKey: keys.workspace, queryFn: getWorkspace }),
  skillTriggers: () => queryOptions({ queryKey: keys.skillTriggers, queryFn: skillTriggers }),
  methodEntities: () =>
    queryOptions({ queryKey: keys.methodEntities, queryFn: methodEntities, staleTime: Infinity }),
  stylePacks: () => queryOptions({ queryKey: keys.stylePacks, queryFn: stylePacks }),
  workPlans: () => queryOptions({ queryKey: keys.workPlans, queryFn: workPlans }),
  periodPlan: (from: string, months: number) =>
    queryOptions({
      queryKey: keys.periodPlan(from, months),
      queryFn: () => planPeriod(from, months),
    }),
  shippedStanding: (profileId: string, collection: string) =>
    queryOptions({
      queryKey: keys.shippedStanding(profileId, collection),
      queryFn: () => shippedStanding(profileId, collection),
    }),
  profileBase: (profileId: string) =>
    queryOptions({
      queryKey: keys.profileBase(profileId),
      queryFn: () => profileBase(profileId),
      // Compiled into the build, or kept in the space: it is another only when
      // the base is changed or its type taken.
      staleTime: Infinity,
    }),
  profileBases: (profileId: string) =>
    queryOptions({
      queryKey: keys.profileBases(profileId),
      queryFn: () => profileBases(profileId),
      staleTime: 0,
    }),
  shippedDeleted: (profileId: string) =>
    queryOptions({
      queryKey: keys.shippedDeleted(profileId),
      queryFn: () => shippedDeleted(profileId),
    }),
  shippedOffers: (profileId: string) =>
    queryOptions({
      queryKey: keys.shippedOffers(profileId),
      queryFn: () => shippedOffers(profileId),
    }),
  spaces: () => queryOptions({ queryKey: keys.spaces, queryFn: listSpaces }),
  currentSpace: () => queryOptions({ queryKey: keys.currentSpace, queryFn: currentSpace }),
  spaceTypes: () => queryOptions({ queryKey: keys.spaceTypes, queryFn: listSpaceTypes }),
  spaceTypeRenewal: (id: string) =>
    queryOptions({
      queryKey: keys.spaceTypeRenewal(id),
      queryFn: () => spaceTypeRenewal(id),
      staleTime: 0,
    }),
  profileRegistry: () => queryOptions({ queryKey: keys.profileRegistry, queryFn: profileRegistry }),
  registryProfile: (id: string, digest: string) =>
    queryOptions({
      queryKey: keys.registryProfile(id, digest),
      queryFn: () => registryProfile(id),
    }),

  works: () => queryOptions({ queryKey: keys.works, queryFn: () => listWorks() }),
  work: (id: string) => queryOptions({ queryKey: keys.work(id), queryFn: () => getWork(id) }),
  calibration: (kind: string, day: string) =>
    queryOptions({
      queryKey: keys.calibration(kind, day),
      queryFn: () => scoreCalibration(kind, day),
    }),
  nextPair: (kind: string) =>
    queryOptions({ queryKey: keys.nextPair(kind), queryFn: () => nextPair(kind) }),
  workPlaces: (kind: string) =>
    queryOptions({ queryKey: keys.workPlaces(kind), queryFn: () => workPlaces(kind) }),
  formsHeld: () => queryOptions({ queryKey: keys.formsHeld, queryFn: formsHeld }),
  cardCounts: (workId: string) =>
    queryOptions({ queryKey: keys.cardCounts(workId), queryFn: () => cardCounts(workId) }),
  timeline: (workId: string) =>
    queryOptions({ queryKey: keys.timeline(workId), queryFn: () => workTimeline(workId) }),
  workChanges: (workId: string) =>
    queryOptions({ queryKey: keys.workChanges(workId), queryFn: () => workChanges(workId) }),
  publications: (workId: string) =>
    queryOptions({
      queryKey: keys.publicationsFor(workId),
      queryFn: () => listPublications(workId),
    }),
  coverView: (workId: string, format: string | null) =>
    queryOptions({
      queryKey: keys.coverView(workId, format),
      queryFn: () => coverView(workId, format),
    }),
  coverBoard: (workId: string) =>
    queryOptions({ queryKey: keys.coverBoard(workId), queryFn: () => coverBoard(workId) }),
  trialBoard: (workId: string) =>
    queryOptions({ queryKey: keys.trialBoard(workId), queryFn: () => trialBoard(workId) }),
  workTakes: (workId: string) =>
    queryOptions({ queryKey: keys.workTakes(workId), queryFn: () => workTakes(workId) }),
  /** What the plugins said of a work, and whether it still holds. Looked at
   *  again when the window comes back into focus, as the work's folder is: a
   *  render finished meanwhile is another file. */
  workChecks: (workId: string, asked: readonly CheckAsked[]) =>
    queryOptions({
      queryKey: keys.workChecks(workId, asked),
      queryFn: () => workChecks(workId, asked),
      refetchOnWindowFocus: 'always',
    }),
  boards: (workId: string) =>
    queryOptions({ queryKey: keys.boards(workId), queryFn: () => workBoards(workId) }),
  frameView: (workId: string) =>
    queryOptions({ queryKey: keys.frameView(workId), queryFn: () => frameView(workId) }),
  sceneFrameView: (sceneId: string) =>
    queryOptions({
      queryKey: keys.sceneFrameView(sceneId),
      queryFn: () => sceneFrameView(sceneId),
    }),
  catalogue: () => queryOptions({ queryKey: keys.catalogue, queryFn: catalogue }),
  shownVibe: (id: string) =>
    queryOptions({ queryKey: keys.shownVibe(id), queryFn: () => shownVibe(id) }),
  worksMedia: () => queryOptions({ queryKey: keys.worksMedia, queryFn: worksMedia }),
  workTags: () => queryOptions({ queryKey: keys.workTags, queryFn: workTags }),
  collections: () => queryOptions({ queryKey: keys.collections, queryFn: listCollections }),
  playlists: () => queryOptions({ queryKey: keys.playlists, queryFn: listPlaylists }),
  playlistReleases: () =>
    queryOptions({ queryKey: keys.playlistReleases, queryFn: listPlaylistReleases }),
  unsortedReleases: () =>
    queryOptions({ queryKey: keys.unsortedReleases, queryFn: listUnsortedReleases }),
  channelPlaylists: () =>
    queryOptions({ queryKey: keys.channelPlaylists, queryFn: listChannelPlaylists }),
  covers: () => queryOptions({ queryKey: keys.covers, queryFn: listCovers }),
  assets: (workId: string) =>
    queryOptions({ queryKey: keys.assetsFor(workId), queryFn: () => listWorkAssets(workId) }),
  /** A work's folder on disk. Looked at again whenever the window comes
      back into focus: the files in it are written by other programs - a
      render finishing, a take exported - and returning to kilna is the
      moment a person expects to see them. */
  folder: (workId: string) =>
    queryOptions({
      queryKey: keys.folderFor(workId),
      queryFn: () => workFolder(workId),
      refetchOnWindowFocus: 'always',
    }),
  /** A work's files as one list (v0.189): its folder's and the recorded
      ones. Looked at again when the window comes back into focus, as the
      folder is, and for the same reason. */
  /** How a work's files stand with the space's cloud (v0.193). Looked at
      again with the folder, since a file freed leaves it. */
  workCloud: (workId: string) =>
    queryOptions({
      queryKey: keys.workCloud(workId),
      queryFn: () => workCloud(workId),
      refetchOnWindowFocus: 'always',
    }),
  cloudTransfers: () => queryOptions({ queryKey: keys.cloudTransfers, queryFn: cloudTransfers }),
  cloudOutside: () =>
    queryOptions({
      queryKey: keys.cloudOutside,
      queryFn: cloudOutsideWorks,
      refetchOnWindowFocus: false,
    }),
  cloudStatus: () => queryOptions({ queryKey: keys.cloudStatus, queryFn: cloudStatus }),
  /** The large picture of a file only the cloud holds (v0.221): asked of
      the cloud once, and kept - the file there is the same until the cloud
      is read again. */
  cloudPicture: (path: string, language: string) =>
    queryOptions({
      queryKey: keys.cloudPicture(path),
      queryFn: () => cloudPicture(path, language),
      staleTime: Infinity,
      retry: false,
    }),
  cloudStorages: () => queryOptions({ queryKey: keys.cloudStorages, queryFn: cloudStorages }),
  cloudOnlyThere: () => queryOptions({ queryKey: keys.cloudOnlyThere, queryFn: cloudOnlyThere }),
  fileStorage: () =>
    queryOptions({
      queryKey: keys.fileStorage,
      queryFn: storageSummary,
      refetchOnWindowFocus: false,
      staleTime: Infinity,
    }),
  files: (workId: string) =>
    queryOptions({
      queryKey: keys.filesFor(workId),
      queryFn: () => workFiles(workId),
      refetchOnWindowFocus: 'always',
    }),
  mediaRoot: () => queryOptions({ queryKey: keys.mediaRoot, queryFn: mediaRoot }),
  mediaMovePlan: (request: MediaMoveRequest) =>
    queryOptions({
      queryKey: keys.mediaMovePlan(
        request.to_root,
        JSON.stringify(request.templates),
        request.rest,
      ),
      queryFn: () => mediaMovePlan(request),
    }),
  /** Never changes while the app runs. */
  mediaDirectory: () =>
    queryOptions({ queryKey: keys.mediaDirectory, queryFn: mediaDirectory, staleTime: Infinity }),

  search: (query: string) =>
    queryOptions({ queryKey: keys.search(query), queryFn: () => search(query) }),
  worksMatching: (query: string) =>
    queryOptions({ queryKey: keys.worksMatching(query), queryFn: () => worksMatching(query) }),

  versions: (workId: string) =>
    queryOptions({ queryKey: keys.versions(workId), queryFn: () => listVersions(workId) }),
  version: (id: string) =>
    queryOptions({ queryKey: keys.version(id), queryFn: () => getVersion(id) }),

  links: (workId: string) =>
    queryOptions({ queryKey: keys.linksFor(workId), queryFn: () => listLinks(workId) }),
  resolvedLinks: (works: string[], versions: string[]) =>
    queryOptions({
      queryKey: keys.resolvedLinks(`${works.join(',')}|${versions.join(',')}`),
      queryFn: () => resolveLinks(works, versions),
    }),

  scenes: (workId: string) =>
    queryOptions({ queryKey: keys.scenesFor(workId), queryFn: () => listScenes(workId) }),
  sceneNotes: (workId: string) =>
    queryOptions({ queryKey: keys.sceneNotesFor(workId), queryFn: () => listSceneNotes(workId) }),
  sceneFrames: (workId: string) =>
    queryOptions({ queryKey: keys.sceneFramesFor(workId), queryFn: () => listSceneFrames(workId) }),
  // Asked afresh whenever the board is opened: the other half of the answer
  // is what a release goes out as, written on another tab under another
  // prefix, and a button hanging on a stale no would stay hidden after it.
  canExportPackage: (workId: string) =>
    queryOptions({
      queryKey: keys.scenePackageFor(workId),
      queryFn: () => canExportPackage(workId),
      staleTime: 0,
    }),

  cuts: (workId: string) =>
    queryOptions({ queryKey: keys.cutsFor(workId), queryFn: () => listCuts(workId) }),
  cutsBefore: (workId: string) =>
    queryOptions({ queryKey: keys.cutsBefore(workId), queryFn: () => cutsBefore(workId) }),
  cutsFrom: (sourceId: string) =>
    queryOptions({ queryKey: keys.cutsFrom(sourceId), queryFn: () => listCutsFrom(sourceId) }),
  shots: (workId: string) =>
    queryOptions({ queryKey: keys.shotsFor(workId), queryFn: () => cutShotList(workId) }),
  parts: (workId: string) =>
    queryOptions({ queryKey: keys.partsFor(workId), queryFn: () => cutParts(workId) }),
  short: (workId: string) =>
    queryOptions({ queryKey: keys.shortFor(workId), queryFn: () => shortView(workId) }),
  shortStyleDefault: () =>
    queryOptions({
      queryKey: keys.shortStyleDefault,
      queryFn: shortStyleDefault,
      staleTime: Infinity,
    }),
  filesConfigDefault: () =>
    queryOptions({
      queryKey: keys.filesConfigDefault,
      queryFn: filesConfigDefault,
      staleTime: Infinity,
    }),
  renamePlan: (workId: string) =>
    queryOptions({ queryKey: keys.renamePlan(workId), queryFn: () => renamePlan(workId) }),

  scoreHistory: (workId: string) =>
    queryOptions({ queryKey: keys.scoreHistory(workId), queryFn: () => scoreHistory(workId) }),
  latestScore: (workId: string) =>
    queryOptions({ queryKey: keys.latestScore(workId), queryFn: () => latestScore(workId) }),
  kindVerdicts: (workId: string) =>
    queryOptions({ queryKey: keys.kindVerdicts(workId), queryFn: () => kindVerdicts(workId) }),

  calendar: () => queryOptions({ queryKey: keys.calendar, queryFn: calendar }),
  releaseQueue: () => queryOptions({ queryKey: keys.releaseQueue, queryFn: releaseQueue }),
  timeOff: () => queryOptions({ queryKey: keys.timeOff, queryFn: listTimeOff }),
  mixtapes: () => queryOptions({ queryKey: keys.mixtapes, queryFn: listMixtapes }),
  marginNotes: (versionId: string) =>
    queryOptions({
      queryKey: keys.marginOf(versionId),
      queryFn: () => listMarginNotes(versionId),
    }),
  releasesForWork: (workId: string) =>
    queryOptions({
      queryKey: keys.releasesForWork(workId),
      queryFn: () => releasesForWork(workId),
    }),
  releaseFields: (releaseId: string) =>
    queryOptions({
      queryKey: keys.releaseFields(releaseId),
      queryFn: () => releaseFields(releaseId),
    }),
  releaseProposals: (releaseId: string) =>
    queryOptions({
      queryKey: keys.releaseProposalsFor(releaseId),
      queryFn: () => releaseProposals(releaseId),
    }),
  releaseAssets: (releaseId: string) =>
    queryOptions({
      queryKey: keys.releaseAssets(releaseId),
      queryFn: () => listReleaseAssets(releaseId),
    }),
  slotPreview: (landing: Landing, day: string) =>
    queryOptions({
      queryKey:
        'work' in landing
          ? keys.slotPreview('work', landing.work, day)
          : keys.slotPreview('release', landing.release, day),
      queryFn: () => previewLanding(landing, day),
    }),

  notesFor: (workId: string) =>
    queryOptions({
      queryKey: keys.notesFor(workId),
      queryFn: () => listNotes({ work_id: workId }),
    }),
  notesMatching: (filter: NoteFilter) =>
    queryOptions({ queryKey: keys.notesMatching(filter), queryFn: () => listNotes(filter) }),
  notesCastable: () => queryOptions({ queryKey: keys.notesCastable, queryFn: () => listNotes() }),
  tags: () => queryOptions({ queryKey: keys.tags, queryFn: listTags }),

  terms: () => queryOptions({ queryKey: keys.terms, queryFn: listTerms }),
  termUses: (id: string) =>
    queryOptions({ queryKey: keys.termUses(id), queryFn: () => termUses(id) }),
  termTopics: () => queryOptions({ queryKey: keys.termTopics, queryFn: listTermTopics }),
  gathered: () =>
    queryOptions({
      queryKey: keys.gathered,
      queryFn: gatheredWords,
      // Counted behind the window, which is told nothing of it: looked at
      // again while the register is open.
      staleTime: 0,
      refetchInterval: 60_000,
    }),
  gatheredCard: (word: string) =>
    queryOptions({ queryKey: keys.gatheredCard(word), queryFn: () => gatheredCard(word) }),
  termPreview: (word: string, forms: readonly string[]) =>
    queryOptions({
      queryKey: keys.termPreview(word, forms),
      queryFn: () => previewTerm(word, [...forms]),
    }),
  textCheck: (
    text: string,
    sung = false,
    workId: string | null = null,
    role: string | null = null,
  ) =>
    queryOptions({
      queryKey: keys.textCheck(text, sung, workId, role),
      queryFn: () => checkText(text, sung, workId ?? undefined, role ?? undefined),
      // A text is typed past in a moment and never asked about again.
      gcTime: 30_000,
    }),
  shelves: () => queryOptions({ queryKey: keys.shelves, queryFn: listShelves }),
  lines: (filter: NoteFilter) =>
    queryOptions({ queryKey: keys.lines(filter), queryFn: () => listLines(filter) }),
  cleanText: (text: string) =>
    queryOptions({
      queryKey: keys.cleanText(text),
      queryFn: () => cleanText(text),
      gcTime: 30_000,
      placeholderData: keepPreviousData,
    }),
  wordsFromTexts: () =>
    queryOptions({ queryKey: keys.wordsFromTexts, queryFn: wordsFromTexts, staleTime: 0 }),
  repeatMarks: (today: string) =>
    queryOptions({ queryKey: keys.repeatMarks(today), queryFn: () => repeatMarks(today) }),
  workRepeats: (workId: string, today: string) =>
    queryOptions({
      queryKey: keys.workRepeats(workId, today),
      queryFn: () => workRepeats(workId, today),
    }),

  characters: (every = false) =>
    queryOptions({ queryKey: keys.characters(every), queryFn: () => listCharacters(every) }),
  characterGroups: () => queryOptions({ queryKey: keys.characterGroups, queryFn: listGroups }),
  cardsMatching: (filter: CardFilter) =>
    queryOptions({ queryKey: keys.cardsMatching(filter), queryFn: () => listCards(filter) }),
  canonLinks: () => queryOptions({ queryKey: keys.canonLinks, queryFn: canonLinks }),
  card: (id: string) => queryOptions({ queryKey: keys.card(id), queryFn: () => readCard(id) }),
  quotas: (subject: QuotaSubject) =>
    queryOptions({
      queryKey: keys.quotas(subject),
      queryFn: () => checkQuotas(subject),
      // Asked when a report opens: a release marked since, or a field
      // written, is measured anew rather than read from before.
      staleTime: 0,
    }),
  bankOffers: (workId: string, field: string) =>
    queryOptions({
      queryKey: keys.bankOffers(workId, field),
      queryFn: () => bankOffers(workId, field),
      // An item is free until somebody takes it, in this window or through
      // an agent: each time the list opens it is read anew.
      staleTime: 0,
    }),
  whatWorked: () => queryOptions({ queryKey: keys.whatWorked, queryFn: whatWorked }),
  proposalCheck: (messageId: string) =>
    queryOptions({
      queryKey: keys.proposalCheck(messageId),
      queryFn: () => checkProposal(messageId),
      staleTime: 0,
    }),
  cardAsSeen: (id: string, lens: Lens) =>
    queryOptions({ queryKey: keys.cardAsSeen(id, lens), queryFn: () => cardAsSeen(id, lens) }),
  canonTimeline: (id: string | null) =>
    queryOptions({
      queryKey: keys.canonTimeline(id),
      queryFn: () => canonTimeline(id ?? undefined),
    }),
  canonProposals: () =>
    queryOptions({
      queryKey: keys.canonProposals,
      queryFn: () => pendingCanonProposals(i18n.resolvedLanguage ?? 'en'),
    }),
  canonReview: (messageId: string) =>
    queryOptions({
      queryKey: keys.canonReview(messageId),
      queryFn: () => reviewCanonProposal(messageId),
    }),

  commentsMatching: (filter: CommentFilter) =>
    queryOptions({ queryKey: keys.commentsMatching(filter), queryFn: () => listComments(filter) }),
  commentStateCounts: (filter: CommentFilter) =>
    queryOptions({
      queryKey: keys.commentStateCounts(filter),
      queryFn: () => commentStateCounts(filter),
    }),
  commentChannels: () => queryOptions({ queryKey: keys.commentChannels, queryFn: commentChannels }),
  commentProposals: () =>
    queryOptions({ queryKey: keys.commentProposals, queryFn: pendingCommentProposals }),

  styleBricksMatching: (typeKey: string | null, query: string) =>
    queryOptions({
      queryKey: keys.styleBricksMatching(typeKey, query),
      queryFn: () =>
        listStyleBricks({
          type_key: typeKey ?? undefined,
          query: query === '' ? undefined : query,
        }),
    }),
  readyStyleBricks: (query: string) =>
    queryOptions({
      queryKey: keys.readyStyleBricks(query),
      queryFn: () => listStyleBricks({ ready_only: true, query: query === '' ? undefined : query }),
    }),
  styleCounts: () => queryOptions({ queryKey: keys.styleCounts, queryFn: styleBrickCounts }),
  styleReferences: (id: string) =>
    queryOptions({ queryKey: keys.styleReferences(id), queryFn: () => styleBrickReferences(id) }),
  styleSlots: () => queryOptions({ queryKey: keys.styleSlots, queryFn: styleSlotValues }),
  /** What the set or the pack that gave a style ships for it now (v0.175). */
  styleShipped: (id: string) =>
    queryOptions({ queryKey: keys.styleShipped(id), queryFn: () => styleBrickShipped(id) }),
  houseStyles: () => queryOptions({ queryKey: keys.houseStyles, queryFn: houseStyles }),
  styleLine: (composition: string, versionId: string) =>
    queryOptions({
      queryKey: keys.styleLine(composition, versionId),
      queryFn: () => readStyleLine(composition, versionId),
    }),
  textLine: (composition: string, workId: string, text: string) =>
    queryOptions({
      queryKey: keys.textLine(composition, workId, text),
      queryFn: () => readTextLine(composition, text, workId),
    }),
  styledWorks: (composition: string) =>
    queryOptions({
      queryKey: keys.styledWorks(composition),
      queryFn: () => styledWorks(composition),
    }),
  writtenLine: (composition: string, workId: string, picks: LinePick[]) =>
    queryOptions({
      queryKey: keys.writtenLine(composition, workId, picks),
      queryFn: () => writeStyleLine({ composition, picks, work_id: workId }),
    }),
  channelDna: (composition: string) =>
    queryOptions({
      queryKey: keys.channelDna(composition),
      queryFn: () => channelDna(composition),
    }),
  phrasesFromTexts: (composition: string) =>
    queryOptions({
      queryKey: keys.phrasesFromTexts(composition),
      queryFn: () => phrasesFromTexts(composition),
      // Read afresh on every opening: a style written a minute ago is what
      // the person opened it to see.
      staleTime: 0,
    }),

  journalFeed: () => queryOptions({ queryKey: keys.journalFeed, queryFn: listJournal }),
  sinceVisit: () => queryOptions({ queryKey: keys.sinceVisit, queryFn: sinceVisit }),
  notices: () => queryOptions({ queryKey: keys.notices, queryFn: listNotices }),
  background: () => queryOptions({ queryKey: keys.background, queryFn: backgroundSettings }),
  telegram: () => queryOptions({ queryKey: keys.telegram, queryFn: telegramState }),
  pinsByThemselves: (executable: string) =>
    queryOptions({
      queryKey: keys.pinsByThemselves(executable),
      queryFn: () => pinsByThemselves(executable),
    }),
  updates: () => queryOptions({ queryKey: keys.updates, queryFn: listUpdates }),
  /** Which line of kilna's this machine follows (v1.38). */
  updateChannel: () => queryOptions({ queryKey: keys.updateChannel, queryFn: updateChannel }),
  newKilna: () =>
    queryOptions({
      queryKey: keys.newKilna,
      queryFn: newKilna,
      retry: false,
      staleTime: 60_000,
      refetchOnWindowFocus: false,
    }),
  quietedNotices: () => queryOptions({ queryKey: keys.quietedNotices, queryFn: quietedNotices }),
  deletions: () => queryOptions({ queryKey: keys.deletions, queryFn: listDeletions }),
  heldOriginals: () => queryOptions({ queryKey: keys.heldOriginals, queryFn: heldOriginals }),
  webp: () => queryOptions({ queryKey: keys.webp, queryFn: picturesState }),
  webpEstimate: () =>
    queryOptions({
      queryKey: keys.webpEstimate,
      queryFn: picturesEstimate,
      staleTime: 0,
      gcTime: 0,
    }),

  dismissals: () => queryOptions({ queryKey: keys.dismissals, queryFn: dismissedFindings }),
  focusNotes: () => queryOptions({ queryKey: keys.focusNotes, queryFn: listFocusNotes }),

  assistantStatus: () => queryOptions({ queryKey: keys.assistantStatus, queryFn: assistantStatus }),
  assistantSettings: () =>
    queryOptions({ queryKey: keys.assistantSettings, queryFn: assistantSettings }),
  actionCosts: (action: string) =>
    queryOptions({ queryKey: keys.actionCosts(action), queryFn: () => actionCosts(action) }),
  // The persona and the methods are edited on another screen.
  questionSight: (workId?: string, versionId?: string) =>
    queryOptions({
      queryKey: keys.questionSight(workId, versionId),
      queryFn: () => questionSight(workId, versionId),
      staleTime: 0,
    }),
  runSight: (workId: string) =>
    queryOptions({ queryKey: keys.runSight(workId), queryFn: () => runSight(workId) }),
  waitingScores: (workId: string) =>
    queryOptions({ queryKey: keys.waitingScores(workId), queryFn: () => waitingScores(workId) }),
  chats: (workId?: string) =>
    queryOptions({ queryKey: keys.chats(workId), queryFn: () => listChatSummaries(workId) }),
  // Keyed by the window's language too: a proposal's body is said in it, and
  // a window that changes language reads the chat again. Everything that
  // refreshes a transcript names it by its first two parts, as before.
  transcript: (chatId: string, language: string = i18n.resolvedLanguage ?? 'en') =>
    queryOptions({
      queryKey: [...keys.transcript(chatId), language] as const,
      queryFn: () => getTranscript(chatId, language),
    }),
  runs: (chatId: string) =>
    queryOptions({ queryKey: keys.runs(chatId), queryFn: () => listRuns(chatId) }),
  activeRuns: () => queryOptions({ queryKey: keys.activeRuns, queryFn: activeRuns }),
  activeTasks: () => queryOptions({ queryKey: keys.activeTasks, queryFn: activeTasks }),
  taskQueue: () => queryOptions({ queryKey: keys.taskQueue, queryFn: taskQueue }),
  armedReceiver: () => queryOptions({ queryKey: keys.armedReceiver, queryFn: armedReceiver }),
  pluginQuotas: () => queryOptions({ queryKey: keys.pluginQuotas, queryFn: pluginQuotas }),
  receiverSettings: () =>
    queryOptions({ queryKey: keys.receiverSettings, queryFn: receiverSettings }),
  activity: () => queryOptions({ queryKey: keys.activity, queryFn: activity }),
  batches: () => queryOptions({ queryKey: keys.batches, queryFn: batches }),
  spend: () => queryOptions({ queryKey: keys.spend, queryFn: () => assistantSpend() }),
  waitingChats: () => queryOptions({ queryKey: keys.waitingChats, queryFn: waitingChats }),
  starred: (workId?: string) =>
    queryOptions({ queryKey: keys.starred(workId), queryFn: () => starredAnswers(workId) }),
  pendingProposals: () =>
    queryOptions({ queryKey: keys.pendingProposals, queryFn: pendingProposals }),
  proposalQueue: (language: string = i18n.resolvedLanguage ?? 'en') =>
    queryOptions({
      queryKey: [...keys.proposalQueue, language] as const,
      queryFn: () => proposalQueue(language),
    }),
  proposalReview: (
    space: string,
    messageId: string,
    language: string = i18n.resolvedLanguage ?? 'en',
  ) =>
    queryOptions({
      queryKey: [...keys.proposalReview(space, messageId), language] as const,
      queryFn: () => reviewProposal(space, messageId, language),
    }),
  taskPreview: (workId: string, action: string, about: TaskAbout) =>
    queryOptions({
      queryKey: keys.taskPreview([
        workId,
        action,
        about.versionId ?? '',
        about.againstId ?? '',
        about.sceneId ?? '',
        about.block ?? '',
        about.attachments ?? [],
      ]),
      queryFn: () => previewTask(workId, action, about),
    }),

  /** What describing a style would send, before it is sent. */
  styleTaskPreview: (id: string, action: string) =>
    queryOptions({
      queryKey: keys.taskPreview(['style', id, action]),
      queryFn: () => previewStyleTask(id, action),
    }),
  /** What an action on a card of the canon would send, before it is sent. */
  cardTaskPreview: (id: string, action: string) =>
    queryOptions({
      queryKey: keys.taskPreview(['card', id, action]),
      queryFn: () => previewCardTask(id, action),
    }),
  /** What drafting a reply would send, before it is sent. */
  commentTaskPreview: (id: string, action: string, language: string) =>
    queryOptions({
      queryKey: keys.taskPreview(['comment', id, action, language]),
      queryFn: () => previewCommentTask(id, action, language),
    }),

  plugins: () => queryOptions({ queryKey: keys.plugins, queryFn: listPlugins }),
  buildSources: (workId: string) =>
    queryOptions({ queryKey: keys.buildSources(workId), queryFn: () => buildSources(workId) }),
  trackLength: (path: string) =>
    queryOptions({ queryKey: keys.trackLength(path), queryFn: () => trackLength(path) }),
  // The build's own lists: they change with the build, never while it runs.
  buildEndings: () =>
    queryOptions({ queryKey: keys.buildEndings, queryFn: buildEndings, staleTime: Infinity }),
  pluginsFolder: () => queryOptions({ queryKey: keys.pluginsFolder, queryFn: pluginsFolder }),
  workspacePath: () => queryOptions({ queryKey: keys.workspacePath, queryFn: workspacePath }),
  // Read from the disk each time it is asked: a file chosen a moment ago may
  // have been saved again since.
  surveyIntake: (request: IntakeRequest) =>
    queryOptions({
      queryKey: keys.intake(request),
      queryFn: () => surveyIntake(request),
      staleTime: 0,
    }),
  surveyFinds: (found: readonly PluginFound[], kind: string | null) =>
    queryOptions({
      queryKey: keys.finds(found, kind),
      queryFn: () => surveyFinds(found, kind),
      staleTime: 0,
      // Another kind for the new works changes a word on some rows: the list
      // stands while it is read again.
      placeholderData: keepPreviousData,
    }),
  logPath: () => queryOptions({ queryKey: keys.logPath, queryFn: logPath }),
  // Read from the disk each time the screen opens: a copy is taken at start,
  // and a size moves with everything that is written.
  spaceCopies: () =>
    queryOptions({ queryKey: keys.spaceCopies, queryFn: spaceCopies, staleTime: 0 }),
  /** The cloud's folder of copies, read once in a while: a listing is a
   *  call to the cloud, and what this machine sends it knows already. */
  spaceCopiesListed: () =>
    queryOptions({
      queryKey: keys.spaceCopiesListed,
      queryFn: spaceCopiesListed,
      staleTime: 5 * 60_000,
      retry: false,
    }),
  storage: () => queryOptions({ queryKey: keys.storage, queryFn: storageReport, staleTime: 0 }),
  /** Read on a press, not on sight: an examination reads the whole database
   *  file. Never stale by itself - what changes it says so. */
  examination: () =>
    queryOptions({
      queryKey: keys.examination,
      queryFn: examineWorkspace,
      staleTime: Infinity,
      enabled: false,
    }),
  historyKeeping: () => queryOptions({ queryKey: keys.historyKeeping, queryFn: historyKeeping }),
  mcpRegistration: () => queryOptions({ queryKey: keys.mcpRegistration, queryFn: mcpRegistration }),
}
