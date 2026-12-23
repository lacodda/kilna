import { useEffect } from 'react'
import { Navigate, Route, Routes, useLocation, useNavigate } from 'react-router'
import { ListMusic, MessageSquare, SlidersHorizontal } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { humanError } from '@/lib/errors'
import { queries } from '@/lib/query/queries'
import { RAIL_WIDTH, useRail } from '@/lib/rail'
import { ProfileContext } from '@/lib/useProfile'
import { ErrorBoundary } from '@/components/ErrorBoundary'
import { ASSISTANT, AssistantLauncher, AssistantTool } from '@/features/assistant/AssistantDrawer'
import { QueueBanner } from '@/features/assistant/QueueBanner'
import { WaitingBanner } from '@/features/assistant/WaitingBanner'
import { HeldBanner } from '@/features/spaces/HeldBanner'
import { ReceiverBanner } from '@/features/receiver/ReceiverBanner'
import { NameSpaceDialog } from '@/features/spaces/NameSpaceDialog'
import { WelcomeDialog } from '@/features/spaces/WelcomeDialog'
import { CoachMark } from '@/components/CoachMark'
import { useOpenRequests } from '@/features/spaces/useOpenRequests'
import { Dock } from '@/shell/Dock'
import { PlayerBar, QUEUE } from '@/shell/PlayerBar'
import { QueueTool } from '@/features/listen/QueueTool'
import { KeyboardSheet } from '@/shell/KeyboardSheet'
import { useShellKeys } from '@/shell/useShellKeys'
import { Outside } from '@/shell/Outside'
import { ResizeEdges } from '@/components/ui/window-frame'
import { Sidebar } from '@/shell/Sidebar'
import { Splash } from '@/shell/Splash'
import { Titlebar } from '@/shell/Titlebar'
import { Panel } from '@/components/ui/panel'
import { AppShell, Screen } from '@/components/ui/app-shell'
import { drawn, screenAt } from '@/app/screens'
import { StyleTool } from '@/features/styles/editor/StyleTool'
import { spreadDock } from '@/lib/dock'
import { STYLE_EDITOR } from '@/lib/styleEditor'
import { Start } from '@/app/Start'
import { generationOf, startIn, useTrail } from '@/lib/trail'

export default function App() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const location = useLocation()

  // Another screen is asked for to be seen: a tool spread over the last one
  // goes back beside it (v1.31).
  useEffect(() => spreadDock(false), [location.pathname])

  // Before the early returns below, because a hook cannot be conditional -
  // and because the shortcuts should answer while the workspace is still
  // loading rather than arriving a moment after the shell does.
  useShellKeys()
  // What each entry of the history was opened from, before any screen reads
  // its way back (v0.194).
  useTrail()
  const { rail, toggle: toggleRail } = useRail()
  // A link or a space's file handed to kilna opens from the first frame on.
  useOpenRequests()

  const { data: workspace, error, isPending } = useQuery(queries.workspace())
  // Which space it is, before any screen asks what was kept for it. One that
  // cannot be read leaves the window without its memory, not without itself.
  const space = useQuery(queries.currentSpace())

  if (isPending || space.isPending) return <Splash />
  if (space.data !== undefined) startIn(space.data.space.id)

  // The static splash from index.html is taken down by <Splash /> on the
  // way through; when the workspace answers before that ever rendered, it
  // is taken down here instead.
  document.getElementById('splash')?.remove()

  if (error !== null) {
    return (
      <div className="flex h-full items-center justify-center p-8">
        <Panel className="max-w-lg p-6">
          <p role="alert" className="text-sm text-bad">
            {t('status.failed', { message: humanError(error) })}
          </p>
        </Panel>
      </div>
    )
  }

  if (workspace.profile === null) {
    return (
      <p role="alert" className="p-8 text-sm text-bad">
        {t('status.noProfile')}
      </p>
    )
  }

  // The way in, before the shell: the title bar and the rail are drawn once
  // the screen kilna was left on is known, and do not name another first.
  if (location.pathname === '/') {
    return (
      <ProfileContext value={workspace.profile}>
        <Start />
      </ProfileContext>
    )
  }

  const openWork = (workId: string, tab?: string) =>
    navigate(tab === undefined ? `/works/${workId}` : `/works/${workId}/${tab}`)
  const screen = location.pathname.split('/')[1] ?? ''
  // Where a crash is reset: the screen, and for a work the work itself - a
  // card that fell over stayed fallen when another work was opened, because
  // every work is the same screen.
  const place = location.pathname.split('/').slice(0, 3).join('/')

  return (
    <ProfileContext value={workspace.profile}>
      {/* The assistant from anywhere — a run belongs to its chat, and the chat
          should not require walking back to the card that started it. It wraps
          the shell rather than sitting beside it because the waiting banner
          inside asks it to open a chat. */}
      <AssistantLauncher space={space.data?.space.id}>
        {/* The frame is dowel's: the title bar runs the width of the
            window, as a system one would, the rail starts under it, and the
            screen takes the corner they leave. Nothing in it scrolls but
            what is inside a `<Screen>`.

            The rail folds to icons from the handle in the title bar. Its
            width is the grid's column rather than the nav's own, so the
            screen beside it grows as it folds instead of leaving a gap; the
            160ms is the only motion, and none under reduced motion. */}
        <AppShell
          sideWidth={RAIL_WIDTH[rail]}
          className="transition-[grid-template-columns] duration-160 ease-out motion-reduce:transition-none"
          top={
            <Titlebar
              works={workspace.works}
              compact={rail === 'compact'}
              onToggleRail={toggleRail}
            />
          }
          side={<Sidebar compact={rail === 'compact'} />}
        >
          {/* The id is for the text on stage: a version given the whole
              content area renders into this box through a portal, rail and
              title bar left in place. */}
          <Dock
            tools={[
              {
                key: ASSISTANT,
                label: t('assistant.title'),
                icon: MessageSquare,
                // A space's own chats: what was open in one is not in the next.
                body: <AssistantTool key={space.data?.space.id} />,
              },
              { key: QUEUE, label: t('listen.title'), icon: ListMusic, body: <QueueTool /> },
              // Only where something is written out of the dictionary: a craft
              // with no composition has no style to build. Nor on the
              // editor's own screen, which has the same bench (v1.32).
              ...((workspace.profile.config.compose ?? []).length === 0 || screen === 'style-editor'
                ? []
                : [
                    {
                      key: STYLE_EDITOR,
                      label: t('styleEditor.title'),
                      icon: SlidersHorizontal,
                      body: <StyleTool key={space.data?.space.id} />,
                      spreads: true,
                    },
                  ]),
            ]}
          >
            <div id="main-area" className="relative flex min-h-0 min-w-0 flex-1 flex-col">
              {/* Above the scroll and outside the screen key: a pending question
                belongs to the workspace rather than to whichever screen is
                open, and it must not replay its entry animation on every
                navigation. */}
              <div className="flex flex-col gap-2 px-4 pt-3 empty:hidden">
                <HeldBanner />
                <WaitingBanner />
                <QueueBanner />
                <ReceiverBanner />
              </div>

              {/* Keyed by the screen so the entry animation replays on
                navigation, but not when moving between works inside the same
                screen - and by how often the screen was started afresh from
                the rail, which draws it anew (v0.197).

                This box does not scroll, and neither does any screen: each
                is held against the height it is handed and lays itself out
                on `components/ui/frame` - a head that stands and a part that
                scrolls. The window having no scrollbar of its own is the
                point. `data-screen-area` is how the tests find it to hold
                every screen to that (`app/smoke.test.tsx`). */}
              <div
                key={`${screen}:${generationOf(screen)}`}
                data-screen-area
                className="screen-in flex min-h-0 flex-1 flex-col overflow-hidden"
              >
                {/* The screen's name as its heading, for a reader who moves
                  by headings: it is written in the title bar, which is no
                  part of the page, and a screen that draws a heading of its
                  own - a work's title, the month - says so (v0.167). Named
                  rather than worded: the word is on the screen already, in
                  the title bar and the rail, and a third copy of it is a
                  third thing to find for whoever looks for the word. */}
                {!screenAt(location.pathname).headed && (
                  <h1 className="sr-only" aria-label={t(screenAt(location.pathname).nav)} />
                )}
                {/* Resetting on the place means a crash does not outlive the
                  route, or the work, that caused it. */}
                <ErrorBoundary resetKey={place}>
                  <Routes>
                    {/* Every screen from the one list the rail and the title
                      bar read too (`app/screens.tsx`). The margins are the
                      mockup's: sixteen at the sides, the head twelve under
                      the title bar, fourteen above the window's edge. */}
                    {drawn(import.meta.env.DEV).map((spec) => (
                      <Route
                        key={spec.key}
                        path={spec.path}
                        element={
                          <Screen scroll="held" pad="none" className="px-4 pt-3 pb-3.5">
                            <CoachMark screen={spec.key} />
                            {spec.render(openWork)}
                          </Screen>
                        }
                      />
                    ))}
                    <Route path="*" element={<Navigate to="/dashboard" replace />} />
                  </Routes>
                </ErrorBoundary>
              </div>
            </div>
          </Dock>
          <PlayerBar space={space.data?.space.id} />
        </AppShell>
      </AssistantLauncher>

      <KeyboardSheet />
      <NameSpaceDialog />
      <WelcomeDialog />
      <ResizeEdges />
      {/* The tray, the badges, the notices said outside the window, and the
          sweep of the coming week at start and whenever the day turns - per
          space, as the sweep was per profile (v0.107). */}
      <Outside key={workspace.profile.id} />
    </ProfileContext>
  )
}
