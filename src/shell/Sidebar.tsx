import { Link, useLocation } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Languages, Monitor, Moon, Sun, type LucideIcon } from 'lucide-react'
import { nextTheme, useTheme, type Theme } from '@/lib/theme'
import { nextLanguage, useLanguage } from '@/lib/language'
import { useProfile } from '@/lib/useProfile'
import { onRail, railAt, SOON, type ScreenSpec } from '@/app/screens'
import { freshByScreen, isProposal, isUnseen, noticeWords } from '@/lib/notices'
import { queries } from '@/lib/query/queries'
import { doorTo, homeOf } from '@/lib/trail'
import { NavColumn, NavGroup, NavRail, NavSpacer, type NavRailItem } from '@/components/ui/nav-rail'
import { StatusDot } from '@/components/ui/status-dot'
import { SpaceSwitcher } from '@/shell/SpaceSwitcher'

const THEME_ICONS: Record<Theme, LucideIcon> = {
  system: Monitor,
  light: Sun,
  dark: Moon,
}

// Each run of entries is a NavRail of its own, stacked in dowel's NavColumn:
// the primitive draws destinations, and the caption and the foot between them
// are the rail a product assembles around it. The column carries the border,
// the padding and the one scroll, under the line's overlay bar, and the runs
// inside it drop their own frames - which kilna used to strip from each run by
// hand, with its own scrolling column around them.

/** Screens whose news is that there is some: a number beside the settings or
 *  the styles would count things of different kinds. */
const DOTTED: readonly string[] = ['styles', 'settings']

interface Props {
  /** Icons only: the words and the version chips are dropped, the names move
   *  into tooltips, the space is its mark alone, and the Library caption
   *  becomes a rule. */
  compact: boolean
}

// The left rail of the app frame: screens, the roadmap's next doors, and the
// footer with settings, theme, language and the space. The brand moved up into
// the title bar in v0.74, where a system title bar would have printed the
// name; the handle that folds this rail to icons sits beside it there.
export function Sidebar({ compact }: Props) {
  const { t } = useTranslation()
  const { key, pathname } = useLocation()
  const { config } = useProfile()
  const { theme, setTheme } = useTheme()
  const { language, setLanguage } = useLanguage()
  const ThemeIcon = THEME_ICONS[theme]

  // The rail is the screens' own list (`app/screens.tsx`): a screen joins its
  // group the day it is added there, in the order it is listed.
  const screens = onRail(import.meta.env.DEV, config)
  // What the bell has new about each screen of the open space (v1.11).
  const notices = useQuery(queries.notices()).data ?? []
  const fresh = freshByScreen(notices)
  const entryOf = (screen: ScreenSpec): NavRailItem => {
    const Icon = screen.rail!.icon
    const name = t(screen.nav)
    // A proposal seen still waits for its answer, in any space: its screen
    // counts them all (v1.16).
    const queue = screen.key === 'proposals'
    const count = queue ? notices.filter(isProposal).length : (fresh.get(screen.key) ?? 0)
    const entry = { id: screen.key, label: name, icon: <Icon /> }
    if (count === 0) return entry
    // The dot says what it is about: a line for each notice behind it.
    const news = DOTTED.includes(screen.key)
      ? notices
          .filter((one) => one.here && one.screen === screen.key && isUnseen(one))
          .map((one) => noticeWords(one, t, config).title)
          .join(' · ')
      : t(queue ? 'proposals.waiting' : 'notices.fresh', { count })
    // Folded to icons there is no end of the row: the news moves into the
    // name, as a promised screen's version does.
    if (compact) return { ...entry, label: `${name} · ${news}` }
    return {
      ...entry,
      end: DOTTED.includes(screen.key) ? (
        <StatusDot status="info" label={news} title={news} />
      ) : (
        <span
          title={news}
          className="inline-flex min-w-4.5 justify-center rounded-full bg-accent-soft px-1.5 font-semibold text-accent"
        >
          <span aria-hidden>{count > 99 ? '99+' : count}</span>
          <span className="sr-only">{news}</span>
        </span>
      ),
    }
  }
  const group = (name: 'work' | 'library' | 'foot') =>
    screens.filter((screen) => screen.rail?.group === name).map(entryOf)

  // A door to a screen the plan promises and the build does not have yet. The
  // chip says which version brings it; folded to icons there is no chip, so
  // the promise moves into the name the tooltip shows.
  const soon = SOON.map((door): NavRailItem => {
    const Icon = door.icon
    const promise = t('nav.soon', { version: door.version })
    return {
      id: door.nav,
      label: compact ? `${t(door.nav)} · ${promise}` : t(door.nav),
      icon: <Icon />,
      soon: true,
      end: (
        <span title={promise} className="rounded-full border border-line px-1.5 font-mono">
          <span aria-hidden>{door.version}</span>
          <span className="sr-only">{promise}</span>
        </span>
      ),
    }
  })

  // A work lights the place it was opened from (v0.194): the calendar for a
  // work opened from the calendar, the catalogue for one opened by a search.
  const active = railAt(homeOf(key, pathname))
  // A screen's entry is a link to it, the rail putting its clothes on the
  // router's: back to the screen as it was left, or - the screen open now -
  // to its start (v0.197).
  const asLink = (item: NavRailItem) => {
    const door = doorTo(item.id, pathname)
    return <Link to={door.to} state={door.state} />
  }
  const run = { activeId: active, collapsed: compact, render: asLink }

  return (
    // The column runs the height of the window, so the footer sits at the
    // bottom because the column reaches it, not because the content does. It
    // scrolls on one axis only: while the width animates, the words of the
    // full menu are wider than the track for a moment and must not draw a bar.
    <NavColumn label={t('nav.rail')} collapsed={compact}>
      <NavRail label={t('nav.screens')} items={group('work')} {...run} />

      {/* Folded, the caption becomes a rule: the grouping still reads, and a
          word cut to three letters would not. */}
      <NavGroup collapsed={compact}>{t('nav.library')}</NavGroup>
      <NavRail label={t('nav.library')} items={[...soon, ...group('library')]} {...run} />

      <NavSpacer>
        <NavRail label={t('nav.data')} items={group('foot')} {...run} />
        {/* The theme and the language are entries of the rail too, dressed
            as the links above them - but they act rather than go, so they are
            a run of their own that answers a press instead of rendering a
            link. */}
        <NavRail
          label={t('nav.appearance')}
          collapsed={compact}
          items={[
            { id: 'theme', label: t(`themeName.${theme}`), icon: <ThemeIcon /> },
            { id: 'language', label: t(`languageName.${language}`), icon: <Languages /> },
          ]}
          onSelect={(id) => {
            if (id === 'theme') setTheme(nextTheme(theme))
            else setLanguage(nextLanguage(language))
          }}
        />
        {/* The open space, and the others a press away (ADR 0077). Folded,
            it is its mark alone. */}
        <div className="px-1 pt-1">
          <SpaceSwitcher compact={compact} />
        </div>
      </NavSpacer>
    </NavColumn>
  )
}
