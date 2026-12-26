import type { ReactNode } from 'react'
import {
  BookOpen,
  Calendar,
  Cloud,
  Disc,
  FileText,
  FlaskConical,
  Gauge,
  History,
  LayoutDashboard,
  List,
  ListVideo,
  MessagesSquare,
  Palette,
  Repeat2,
  Scale,
  Settings,
  Shapes,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  UsersRound,
  Wrench,
  type LucideIcon,
} from 'lucide-react'
import type { ProfileConfig } from '@/lib/api/types'
import { cloudPlaced } from '@/lib/cloud'
import { hasCanon } from '@/lib/canon'
import { hasCharacters } from '@/lib/characters'
import { hasLab } from '@/lib/lab'
import { hasPlaylists } from '@/lib/playlists'
import { styleTypesOf } from '@/lib/useProfile'
import { Catalogue } from '@/features/catalogue/Catalogue'
import { CalendarView } from '@/features/calendar/CalendarView'
import { CalibrationView } from '@/features/calibration/CalibrationView'
import { CanonView } from '@/features/canon/CanonView'
import { CharactersView } from '@/features/characters/CharactersView'
import { CollectionsView } from '@/features/collections/CollectionsView'
import { CloudOutsideView } from '@/features/cloud/CloudOutsideView'
import { CommentsView } from '@/features/comments/CommentsView'
import { DashboardView } from '@/features/dashboard/DashboardView'
import { JournalView } from '@/features/journal/JournalView'
import { NotesView } from '@/features/notes/NotesView'
import { PairsView } from '@/features/pairs/PairsView'
import { PlaylistsView } from '@/features/playlists/PlaylistsView'
import { ProposalsView } from '@/features/proposals/ProposalsView'
import { RegisterView } from '@/features/register/RegisterView'
import { SettingsView } from '@/features/settings/SettingsView'
import { Styleguide } from '@/features/styleguide/Styleguide'
import { StyleSection } from '@/features/styles/editor/StyleSection'
import { StylesView } from '@/features/styles/StylesView'
import { ToolsView } from '@/features/tools/ToolsView'
import { TrashView } from '@/features/trash/TrashView'
import { WorksScreen } from '@/features/work/WorksScreen'

/** Open a work, on a tab when one is named. */
export type OpenWork = (workId: string, tab?: string) => void

export interface ScreenSpec {
  /** The first segment of its address. */
  key: string
  /** The route, as the router reads it. */
  path: string
  /** The word that names it: in the rail, the title bar and the shortcut sheet. */
  nav: string
  /** Where the rail shows it; absent for a screen reached only from another. */
  rail?: {
    group: 'work' | 'library' | 'foot'
    icon: LucideIcon
    /** Only where the craft has it. */
    when?: (config: ProfileConfig) => boolean
  }
  /**
   * The letter after `g` that jumps here. The initials of the English names,
   * which is what makes them memorable - and they stay put when the interface
   * is read in another language, because a shortcut that moved with the
   * translation would have to be relearned per language.
   */
  jump?: string
  /** For a screen with no door of its own in the rail: the entry it belongs to,
   *  and how the palette, which does offer it, draws it. */
  under?: { key: string; icon: LucideIcon }
  /** Development builds only. */
  dev?: boolean
  /**
   * The screen draws a first-level heading of its own - a work's title, the
   * calendar's month. Every other screen is named by the frame it is drawn
   * in (v0.167): a reader who moves by headings had none to land on, on
   * eleven screens of thirteen.
   */
  headed?: boolean
  render: (open: OpenWork) => ReactNode
}

/**
 * Every screen of the window, in the order the rail shows them.
 *
 * One list, read by the router, the rail, the title bar, the palette and the
 * keyboard.
 * Until v0.77 each of the four kept its own, and a screen added to one and
 * forgotten in another was named "Catalogue" in the title bar (styles, notes
 * and comments, in turn) or reached by no shortcut the sheet admitted to.
 */
export const SCREENS: readonly ScreenSpec[] = [
  {
    // Where the app opens the first time (`Start`): the first question is
    // what needs deciding, not what exists.
    key: 'dashboard',
    path: '/dashboard',
    nav: 'nav.dashboard',
    rail: { group: 'work', icon: LayoutDashboard },
    jump: 'd',
    render: (open) => <DashboardView onSelect={open} />,
  },
  {
    // The list of works. Its table scrolls both ways inside, so the sideways
    // bar stays at the bottom of the window. There is no separate Works entry:
    // a second door to the same things only made you choose between them.
    key: 'catalogue',
    path: '/catalogue',
    nav: 'nav.catalogue',
    rail: { group: 'work', icon: List },
    jump: 'c',
    render: (open) => <Catalogue key="catalogue" onSelect={open} />,
  },
  {
    // An open work is named after the catalogue when it was opened from
    // nowhere in particular; opened from a place, its trail, its way back and
    // the rail name that place (v0.194). Its header stands still and the open
    // tab scrolls inside itself. The open tab is part of the address, so a
    // tab can be linked to directly; it is changed in place.
    key: 'works',
    path: '/works/:workId?/:tab?',
    nav: 'nav.catalogue',
    headed: true,
    render: () => <WorksScreen />,
  },
  {
    // Two works of a kind side by side, and which is stronger (v1.39). From
    // the catalogue, whose order it makes; the kind is in the address.
    key: 'pairs',
    path: '/pairs/:kind?',
    nav: 'nav.pairs',
    under: { key: 'catalogue', icon: Scale },
    headed: true,
    render: () => <PairsView />,
  },
  {
    // Old works scored again with the old marks out of sight (v1.39), and how
    // far the marks moved: this month's, or the ones named in the address.
    key: 'calibration',
    path: '/calibration/:kind?',
    nav: 'nav.calibration',
    under: { key: 'catalogue', icon: Gauge },
    headed: true,
    render: () => <CalibrationView />,
  },
  {
    // The queue scrolls inside its own column and the month it is being read
    // against stays on screen.
    key: 'calendar',
    path: '/calendar',
    nav: 'nav.calendar',
    rail: { group: 'work', icon: Calendar },
    jump: 'k',
    headed: true,
    render: (open) => <CalendarView onSelect={open} />,
  },
  {
    // Whatever assistants proposed and nobody has answered, in every space
    // (v1.16). The open one is in the address, so the bell can lead to it.
    key: 'proposals',
    path: '/proposals/:messageId?',
    nav: 'nav.proposals',
    rail: { group: 'work', icon: Sparkles },
    jump: 'q',
    render: (open) => <ProposalsView onSelect={open} />,
  },
  {
    // What works on files from disk rather than on the space's works
    // (v0.176): a simple video from a picture and a track, into a work or a
    // file. The open tool is in the address, as a section of Settings is.
    key: 'tools',
    path: '/tools/:tool?',
    nav: 'nav.tools',
    rail: { group: 'work', icon: Wrench },
    render: () => <ToolsView />,
  },
  {
    // The albums, books and seasons, first of the library as the mockup has
    // them: a grid of cards, the open one a panel beside it. The open
    // collection is in the address, so back walks between collections.
    key: 'collections',
    path: '/collections/:collectionId?',
    nav: 'nav.collections',
    rail: { group: 'library', icon: Disc },
    render: () => <CollectionsView />,
  },
  {
    // What the channel gathers its releases into (ADR 0146), beside the
    // collections: those hold works, these hold what goes out. Only where a
    // door asks for them. The open playlist is in the address, so a chip on a
    // release's card lands on one and back walks between them.
    key: 'playlists',
    path: '/playlists/:playlistId?',
    nav: 'nav.playlists',
    rail: { group: 'library', icon: ListVideo, when: hasPlaylists },
    jump: 'p',
    render: () => <PlaylistsView />,
  },
  {
    // The list and the open note each scroll inside their own column, and
    // the note's tags stay on the window's bottom edge. The open note is in
    // the address, so back walks between notes.
    key: 'notes',
    path: '/notes/:noteId?',
    nav: 'nav.notes',
    rail: { group: 'library', icon: FileText },
    jump: 'n',
    render: () => <NotesView />,
  },
  {
    // The world the works are made from (ADR 0043), beside the notes and the
    // styles it stands with in the mockup - only where the craft keeps one.
    // The open card is in the address, so back walks between cards and a
    // search hit lands on one.
    key: 'canon',
    path: '/canon/:cardId?',
    nav: 'nav.canon',
    rail: { group: 'library', icon: BookOpen, when: hasCanon },
    render: () => <CanonView />,
  },
  {
    // Who the works are about (v1.20, ADR 0179): the cards of the canon that
    // are somebody, by their faces - under the canon they are written in, and
    // only where the craft has any. The open one is in the address (v1.21).
    key: 'characters',
    path: '/characters/:cardId?',
    nav: 'nav.characters',
    rail: { group: 'library', icon: UsersRound, when: hasCharacters },
    render: () => <CharactersView />,
  },
  {
    // The register of repeats (ADR 0044): what the works have spent, every
    // term with how many works carry it now. Every craft repeats itself, so
    // every craft has one. The open term is in the address, so a term in a
    // text's strip lands on it and back walks between terms.
    key: 'register',
    path: '/register/:termId?',
    nav: 'nav.register',
    rail: { group: 'library', icon: Repeat2 },
    jump: 'r',
    render: () => <RegisterView />,
  },
  {
    // The inbox of the audience's comments, laid out the same way: the list
    // and the open comment scroll apart.
    key: 'comments',
    path: '/comments/:commentId?',
    nav: 'nav.comments',
    rail: { group: 'library', icon: MessagesSquare },
    render: () => <CommentsView />,
  },
  {
    // Only where the craft has a dictionary: a profile that names no style
    // types has none, and a door to an empty room is worse than none. The
    // open style is in the address, as an open note is, so back walks
    // between styles.
    key: 'styles',
    path: '/styles/:styleId?',
    nav: 'nav.styles',
    rail: { group: 'library', icon: Shapes, when: (config) => styleTypesOf(config).length > 0 },
    render: () => <StylesView />,
  },
  {
    // The bench the dock opens beside a song, as a section of its own
    // (v1.32): a craft that writes nothing out of its dictionary has none.
    key: 'style-editor',
    path: '/style-editor/:workId?',
    nav: 'nav.styleEditor',
    rail: {
      group: 'library',
      icon: SlidersHorizontal,
      when: (config) => (config.compose ?? []).length > 0,
    },
    render: () => <StyleSection />,
  },
  {
    // The experiments (v1.36): the catalogue held to their kind, with
    // filters of its own, and only where the craft has a kind for them.
    key: 'lab',
    path: '/lab',
    nav: 'nav.lab',
    rail: { group: 'library', icon: FlaskConical, when: hasLab },
    jump: 'l',
    render: (open) => <Catalogue key="lab" lab onSelect={open} />,
  },
  {
    key: 'journal',
    path: '/journal',
    nav: 'nav.journal',
    rail: { group: 'library', icon: History },
    jump: 'j',
    render: () => <JournalView />,
  },
  {
    key: 'trash',
    path: '/trash',
    nav: 'nav.trash',
    rail: { group: 'library', icon: Trash2 },
    jump: 't',
    render: () => <TrashView />,
  },
  {
    // What the cloud holds outside the works' folders (v0.262): only for a
    // space placed in a cloud - a door to an empty room is worse than none.
    // The title bar's cloud and Settings - Files lead here too.
    key: 'cloud',
    path: '/cloud',
    nav: 'nav.cloudOutside',
    rail: { group: 'library', icon: Cloud, when: cloudPlaced },
    render: () => <CloudOutsideView />,
  },
  {
    // The living inventory of the design system, in development builds.
    key: 'styleguide',
    path: '/styleguide',
    nav: 'nav.styleguide',
    rail: { group: 'foot', icon: Palette },
    dev: true,
    render: () => <Styleguide />,
  },
  {
    // The section is part of the address, like a card's tab: the rail's
    // Settings link goes back to the section left, and from Settings itself
    // to the first one (v0.197). Only the section scrolls, and the
    // list of sections stands.
    key: 'settings',
    path: '/settings/:section?',
    nav: 'nav.data',
    rail: { group: 'foot', icon: Settings },
    jump: 's',
    render: () => <SettingsView />,
  },
]

/** A door in the rail to a screen still to come, with the version bringing it. */
export interface SoonSpec {
  nav: string
  icon: LucideIcon
  version: string
}

/** Screens promised by the plan, drawn as dimmed doors in the rail. None is
 * waiting since the collections arrived in v0.92. */
export const SOON: readonly SoonSpec[] = []

/** The screens this build draws: development ones only in development. */
export const drawn = (dev: boolean): readonly ScreenSpec[] =>
  SCREENS.filter((screen) => dev || screen.dev !== true)

/**
 * The screens the rail offers this profile: drawn in this build, and in its
 * craft. The palette's Screens group reads the same list, so the two can
 * never offer different doors.
 */
export const onRail = (dev: boolean, config: ProfileConfig): readonly ScreenSpec[] =>
  drawn(dev).filter((screen) => screen.rail !== undefined && (screen.rail.when?.(config) ?? true))

/** The screens the palette offers: the rail's, and the ones under them. */
export const offered = (
  dev: boolean,
  config: ProfileConfig,
): readonly { screen: ScreenSpec; icon: LucideIcon }[] => {
  const doors = new Set(onRail(dev, config))
  return drawn(dev).flatMap((screen) => {
    const icon = doors.has(screen) ? screen.rail?.icon : screen.under?.icon
    return icon === undefined ? [] : [{ screen, icon }]
  })
}

/**
 * The screen at `pathname`, by the first segment of the address. An address
 * no screen has is sent to the dashboard by the router, so that is what it is.
 */
export function screenAt(pathname: string): ScreenSpec {
  const segment = pathname.split('/')[1] ?? ''
  return SCREENS.find((screen) => screen.key === segment) ?? SCREENS[0]!
}

/** Whether `pathname` is a screen this build and this craft have: what the
 *  window was left on may be neither any more (v0.245). */
export const isThere = (pathname: string, config: ProfileConfig): boolean =>
  drawn(import.meta.env.DEV).some(
    (screen) => screen.key === pathname.split('/')[1] && (screen.rail?.when?.(config) ?? true),
  )

/**
 * The rail entry lit at `pathname`.
 *
 * A screen's own, or - for a screen the rail does not show - the entry it is
 * named after. An open work is called Catalogue in the title bar and its trail
 * leads back there, so the rail says the same: without this the rail lit
 * nothing at all while a work was open, and the one screen used most had no
 * "you are here". Since v0.194 the rail is handed the place a work was
 * opened from (`homeOf` in `lib/trail`), and a work's own address reaches here
 * only when it was opened from nowhere in particular.
 */
export function railAt(pathname: string): string | undefined {
  const here = screenAt(pathname)
  if (here.rail !== undefined) return here.key
  if (here.under !== undefined) return here.under.key
  return SCREENS.find((screen) => screen.rail !== undefined && screen.nav === here.nav)?.key
}
