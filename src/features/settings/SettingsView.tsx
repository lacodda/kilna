import { Badge } from '@/components/ui/badge'
import { useProfile } from '@/lib/useProfile'
import { Navigate, NavLink, useParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { queries } from '@/lib/query/queries'
import { SectionNav } from '@/components/ui/section-nav'
import { StatusDot } from '@/components/ui/status-dot'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { AgentsSection } from '@/features/settings/AgentsSection'
import { AssistantSection } from '@/features/settings/AssistantSection'
import { CardSection } from '@/features/settings/CardSection'
import { AboutSection } from '@/features/settings/AboutSection'
import { DataSection } from '@/features/settings/DataSection'
import { FilesSection } from '@/features/settings/FilesSection'
import { GeneralSection } from '@/features/settings/GeneralSection'
import { PluginsSection } from '@/features/settings/PluginsSection'
import { ProfileDraftBar } from '@/features/settings/ProfileDraftBar'
import { SkillsSection } from '@/features/settings/SkillsSection'
import { ProfileSection } from '@/features/settings/ProfileSection'
import { NoticeSources } from '@/features/settings/NoticeSources'
import { RemindersSection } from '@/features/settings/RemindersSection'
import { ShortsSection } from '@/features/settings/ShortsSection'
import { SpacesSection } from '@/features/settings/SpacesSection'
import { TelegramSection } from '@/features/settings/TelegramSection'
import { useProfileDraft } from '@/features/settings/useProfileDraft'
import { useKeptScroll } from '@/lib/trail'

/**
 * The sections of Settings, in the order they are listed.
 *
 * Until v0.74 everything sat on one page: the whole profile editor, the status
 * check, a switch for the card, export, backup, import and the MCP command, in
 * one scroll. Nobody could find the one thing they came for. Each section is
 * now its own address, so it can be linked to and the back button walks
 * between them - the same reason a card's tab is in the URL.
 */
export const SECTIONS = [
  'general',
  'card',
  'assistant',
  'agents',
  'spaces',
  'telegram',
  'about',
  'profile',
  'skills',
  'shorts',
  'files',
  'reminders',
  'plugins',
  'data',
] as const
export type Section = (typeof SECTIONS)[number]

/**
 * The settings fall in two, as they are kept (v0.109, ADR 0077): the
 * application's - the window, the assistant, the spaces themselves - the same
 * whatever space is open, and the open space's own - its profile, what its
 * plugins are told, its data - which open with it.
 */
const GROUPS: { key: 'app' | 'space'; sections: readonly Section[] }[] = [
  {
    key: 'app',
    sections: ['general', 'card', 'assistant', 'agents', 'spaces', 'telegram', 'about'],
  },
  {
    key: 'space',
    sections: ['profile', 'skills', 'shorts', 'files', 'reminders', 'plugins', 'data'],
  },
]

const DEFAULT_SECTION: Section = 'general'

/** The sections that edit the profile's draft: each shows that it waits, and
 *  the bar that saves it. */
const DRAFTED: readonly Section[] = ['profile', 'skills', 'shorts', 'files']

function isSection(value: string | undefined): value is Section {
  return value !== undefined && (SECTIONS as readonly string[]).includes(value)
}

function Body({ section }: { section: Section }) {
  switch (section) {
    case 'general':
      return <GeneralSection />
    case 'card':
      return <CardSection />
    case 'profile':
      return <ProfileSection />
    case 'skills':
      return <SkillsSection />
    case 'shorts':
      return <ShortsSection />
    case 'reminders':
      return (
        <div className="flex flex-col gap-6">
          <NoticeSources />
          <RemindersSection />
        </div>
      )
    case 'files':
      return <FilesSection />
    case 'assistant':
      return <AssistantSection />
    case 'plugins':
      return <PluginsSection />
    case 'data':
      return <DataSection />
    case 'agents':
      return <AgentsSection />
    case 'spaces':
      return <SpacesSection />
    case 'telegram':
      return <TelegramSection />
    case 'about':
      return <AboutSection />
  }
}

export function SettingsView() {
  const { t } = useTranslation()
  const { section } = useParams()
  // Read here as well as in the editor: the profile's draft outlives the
  // section (`lib/profileDraft`), so the list says it is waiting from any
  // section, and the bar that saves it stands at the foot of the pane.
  const draft = useProfileDraft()
  const space = useQuery(queries.currentSpace()).data?.space
  const cutsShorts = useProfile().config.work_kinds.some((kind) => kind.excerpt === true)
  // How far down the section was, for the way back and the rail (v0.197).
  const kept = useKeptScroll('settings.section')

  if (!isSection(section)) {
    return <Navigate to={`/settings/${DEFAULT_SECTION}`} replace />
  }

  return (
    // The nav does not move at all, and `sticky` could not give that: sticky
    // travels with the page until it reaches its offset, so a long section on
    // the right dragged the whole list up as far as the screen's title
    // before pinning - which reads as a menu that scrolls, because for those
    // first pixels it does. Only the section scrolls instead, and the nav is
    // a column of the window's height beside it, the width of the app's own
    // rail. It stays beside the section at every width: stacked above it on a
    // narrow window, the whole screen scrolled as one.
    <Frame>
      <ListDetail
        open
        width="rail"
        list={
          <Pane label={t('settings.title')} bodyClassName="flex flex-col gap-4 p-1.5">
            {/* Each section by its name and a line of what is in it, so a
                section is chosen by its contents rather than guessed from a
                word - which is also why the open section draws no heading of
                its own: the row beside it already says both. The two lists
                are captioned by whose settings they are: the application's,
                and the open space's by its name (ADR 0077). */}
            {GROUPS.map((group) => (
              <SectionNav
                key={group.key}
                label={
                  group.key === 'space' && space !== undefined
                    ? t('settings.groups.space', { name: space.name })
                    : t(`settings.groups.${group.key}`)
                }
                activeId={section}
                // A space whose craft cuts no shorts has no style of them to
                // build: the section is not listed there.
                items={group.sections
                  .filter((entry) => entry !== 'shorts' || cutsShorts)
                  .map((entry) => ({
                    id: entry,
                    // Every name in the weight of the mockup's list, not only the
                    // open one: the tint already says which is open, and a name
                    // that thickens on selection makes the row beside it look
                    // like a lesser section.
                    label: (
                      <>
                        <span className="font-semibold text-text">
                          {t(`settings.section.${entry}`)}
                        </span>
                        <WaitingCount entry={entry} />
                        {DRAFTED.includes(entry) && draft.dirty && (
                          <StatusDot
                            status="warn"
                            size="sm"
                            label={t('settings.unsaved')}
                            className="ml-1.5 align-middle"
                          />
                        )}
                      </>
                    ),
                    description: t(`settings.hint.${entry}`),
                  }))}
                // A link, so the back button walks between sections and one can
                // be opened by address.
                render={(item) => <NavLink to={`/settings/${item.id}`} />}
              />
            ))}
          </Pane>
        }
        detail={
          // Each section its own box: one opened starts at its top.
          <Pane
            key={section}
            viewportRef={kept}
            label={t(`settings.section.${section}`)}
            bodyClassName="flex flex-col px-4.5 py-4"
            // The profile is the one section with a Save: its bar stands at
            // the foot of the pane, in sight however far down the edit was,
            // and only while there is something to save.
            foot={
              DRAFTED.includes(section) && draft.dirty ? (
                <ProfileDraftBar draft={draft} />
              ) : undefined
            }
          >
            <Body section={section} />
          </Pane>
        }
      />
    </Frame>
  )
}

/**
 * How many shipped versions wait beside the owner's entries, by the section
 * that shows them (ADR 0087): the actions in Skills, the rest in Profile.
 * Nothing waits, nothing is drawn.
 */
function WaitingCount({ entry }: { entry: Section }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const offers = useQuery({
    ...queries.shippedOffers(profile.id),
    enabled: entry === 'profile' || entry === 'skills',
  }).data
  if (offers === undefined) return null
  const count = offers.filter((offer) =>
    entry === 'skills' ? offer.collection === 'prompts' : offer.collection !== 'prompts',
  ).length
  if (count === 0) return null
  return (
    <Badge
      variant="accent"
      className="ml-1.5 align-middle"
      title={t('settings.shipped.waiting', { count })}
    >
      {count}
    </Badge>
  )
}
