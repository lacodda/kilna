import type { Tab } from '@/features/work/tabs'
import { IDS } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The places a test can open the window at, on the studio of
 * `test/workspace.ts`: every screen, and every tab each kind of work draws.
 *
 * Each names a line of the studio the place must show. Without one, a screen
 * stuck on its skeleton - or on the splash - would pass every other check.
 */

export const SCREENS: [path: string, shows: string][] = [
  ['/dashboard', 'Harbour Lights'],
  ['/catalogue', 'Harbour Lights'],
  ['/calendar', 'Paper Lanterns (clip)'],
  // The studio has one song with a text: nothing to hold it against.
  ['/pairs', en.pairs.none],
  ['/calibration', en.calibration.nothing],
  ['/proposals', en.proposals.none],
  // Without the renderer installed the tool says where it is turned on.
  ['/tools', en.build.noRenderer],
  ['/collections', 'Riverside'],
  [`/collections/${IDS.collection}`, en.collections.works],
  ['/playlists', 'Night Roads'],
  [`/playlists/${IDS.playlist}`, en.playlists.releases],
  // The first shelf is the phrases (ADR 0064); the studio keeps none.
  ['/notes', en.notes.linesEmpty],
  ['/notes?kind=note', 'A song about tides'],
  [`/notes/${IDS.note}`, 'Something about the tide going out and taking the day with it.'],
  ['/comments', 'The shot on the bridge is beautiful.'],
  [`/comments/${IDS.comment}`, 'Paper Lanterns (clip)'],
  ['/canon', 'The lantern keeper'],
  ['/characters', 'The lantern keeper'],
  [`/canon/${IDS.character}`, 'A long grey coat and a pole hung with paper lanterns.'],
  ['/canon?timeline', 'Has sold lanterns by the bridge since the flood.'],
  ['/register', en.register.empty],
  ['/style-editor', en.styleEditor.pickSong],
  ['/lab', 'Breaks under guitars'],
  ['/styles', 'Dusk over water'],
  [`/styles/${IDS.brick}`, en.styles.describe],
  ['/journal', '“Harbour Lights” added.'],
  ['/trash', 'An old idea'],
  ['/cloud', en.cloudOutside.noCloud],
  ['/settings', en.nav.data],
]

/** The tabs a kind draws, each with a line of the studio it must show. */
export const CARD_TABS: [workId: string, tab: Tab, shows: string][] = [
  [IDS.song, 'overview', 'BPM'],
  [IDS.song, 'versions', 'Second pass'],
  [IDS.song, 'score', 'Does the chorus stay with you after one listen?'],
  [IDS.song, 'links', 'Paper Lanterns (clip)'],
  [IDS.song, 'conception', 'Paper Lanterns'],
  [IDS.song, 'assistant', 'Tighten the chorus'],
  // The work's axis (v0.91): a version and the one it was written from.
  [IDS.song, 'history', 'Lyrics v2 · Second pass · from v1'],
  [IDS.video, 'overview', 'Paper Lanterns (clip)'],
  [IDS.video, 'versions', 'A girl lets a paper lantern go at dusk'],
  // A heading of the board, drawn only once its scenes have arrived: since
  // v0.81 every cell is a field, and what a scene says is a field's value.
  [IDS.video, 'scenes', en.scenes.readiness],
  // A cover with nothing in it opens on its board of ideas (v0.89).
  [IDS.video, 'cover', en.ideas.own],
  // The simple video on two tracks (v0.149), with the renderer installed.
  [IDS.video, 'build', en.build.v1],
  [IDS.video, 'cuts', 'Paper Lanterns'],
  [IDS.video, 'score', 'Paper Lanterns (clip)'],
  [IDS.video, 'files', 'Paper Lanterns (clip)'],
  [IDS.video, 'links', 'soundtrack'],
  [IDS.video, 'conception', 'An old man who sells lanterns by the bridge.'],
  [IDS.video, 'comments', 'The shot on the bridge is beautiful.'],
  [IDS.video, 'assistant', 'Paper Lanterns (clip)'],
  [IDS.video, 'history', 'Paper Lanterns (clip)'],
  // The frame the short wears and what it lacks (v0.168).
  [IDS.short, 'build', en.shorts.madeOf],
  [IDS.short, 'cuts', 'Paper Lanterns (clip)'],
  // An experiment's board, empty (v0.95): where to start.
  [IDS.lab, 'trials', en.trials.emptyBoard],
  // The song's audio release, a work of its own since v0.86: its releases
  // and files are its own, not the song's.
  [IDS.audio, 'overview', 'Paper Lanterns — audio'],
  // The shape its YouTube release asks for, lit: it holds one.
  [IDS.audio, 'cover', '16:9 · YouTube'],
  // The loop's prompt, written by the backend from the frame's settings.
  [IDS.audio, 'frame', 'the lantern turns slowly on the current'],
  // Its release, on its overview since v0.90: a publication goes out once.
  [IDS.audio, 'overview', 'Sep 22'],
  [IDS.audio, 'files', 'Paper Lanterns — audio'],
  [IDS.audio, 'links', 'Paper Lanterns'],
]
