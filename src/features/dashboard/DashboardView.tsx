import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueries, useQuery } from '@tanstack/react-query'
import { CalendarDays, Check, RotateCcw, SlidersHorizontal } from 'lucide-react'
import { dismissFinding, restoreFinding } from '@/lib/api/focus'
import type { Dismissal, ScheduledRelease, ScoredWork } from '@/lib/api/types'
import { aside, inHand, isQuiet, summarise, type Dashboard } from '@/lib/dashboard'
import {
  dismissalKey,
  findings,
  linesDue,
  plansDue,
  rhythmGaps,
  rhythmGoals,
  visible,
  type Finding,
  scoresAgain,
} from '@/lib/findings'
import { today } from '@/lib/month'
import { channelFindings } from '@/lib/channelApart'
import { kindPanel, panelsOf, WEEK, type SidePanel } from '@/lib/panels'
import { playlistFindings } from '@/lib/playlistChecks'
import { hasPlaylists } from '@/lib/playlists'
import { publishersOf } from '@/lib/publishers'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { SectionLabel } from '@/components/ui/panel'
import { SkeletonList } from '@/components/ui/skeleton'
import { Frame, Pane } from '@/components/ui/frame'
import { Scroll } from '@/components/Scroll'
import { Loaded } from '@/components/Loaded'
import { CommentsWidget } from '@/features/dashboard/CommentsWidget'
import { FindingsWidget } from '@/features/dashboard/FindingsWidget'
import { InHand } from '@/features/dashboard/InHand'
import { LeadPanel } from '@/features/dashboard/LeadPanel'
import { NotesWidget } from '@/features/dashboard/NotesWidget'
import { NumbersWidget } from '@/features/dashboard/NumbersWidget'
import { Overdue } from '@/features/dashboard/Overdue'
import { PanelColumn } from '@/features/dashboard/PanelColumn'
import { QuotaWidget } from '@/features/dashboard/QuotaWidget'
import { RecentWidget } from '@/features/dashboard/RecentWidget'
import { RhythmWidget } from '@/features/dashboard/RhythmWidget'
import { RunningWidget } from '@/features/dashboard/RunningWidget'
import { SinceWidget } from '@/features/dashboard/SinceWidget'
import { SlotCard } from '@/features/dashboard/SlotCard'
import { usePanels } from '@/features/dashboard/usePanels'
import { WeekRow } from '@/features/dashboard/WeekRow'
import { WorkedWidget } from '@/features/dashboard/WorkedWidget'
import { WorksWidget } from '@/features/dashboard/WorksWidget'
import { useKeptScroll } from '@/lib/trail'

interface Props {
  onSelect: (workId: string, tab?: string) => void
}

/**
 * The first screen: what goes out this week, what is being made, and what the
 * space is doing - panels in two columns that each scroll on their own.
 *
 * The lead column is the day's business: the week, and the work in hand, a
 * panel for each kind of it (v1.18). The side column is glanced at: the works
 * opened lately, what runs, what is worth doing, what happened since. Which
 * panels stand and in what order is the space's own (v1.19, `lib/panels`),
 * changed right here by "Set up".
 *
 * It asks few questions of its own about the work - the catalogue's rows and
 * the calendar's slots are the same two queries the other screens make, read
 * a third way. A dashboard with a query of its own would be a second place for
 * "is this ready" to be decided, and the two would drift apart.
 *
 * Nearly everything here is a way into something else: it is a place to look
 * before deciding where to go. The stars and the plans whose day has passed
 * (`Overdue`) are answered here.
 */
export function DashboardView({ onSelect }: Props) {
  const works = useQuery(queries.catalogue())
  const slots = useQuery(queries.calendar())
  // Awaited with the other two: a finding the person has already put away must
  // not flash up while their answer is on its way.
  const dismissals = useQuery(queries.dismissals())

  const skeleton = <SkeletonList rows={6} />

  // The screen holds the window's height; each column scrolls under it.
  // Three reads, each with its own way back when it fails.
  return (
    <Frame>
      <Loaded query={works} fill skeleton={skeleton}>
        {(catalogue) => (
          <Loaded query={slots} fill skeleton={skeleton}>
            {(calendar) => (
              <Loaded query={dismissals} fill skeleton={skeleton}>
                {(dismissed) => (
                  <Summary
                    works={catalogue}
                    slots={calendar}
                    dismissed={dismissed}
                    onSelect={onSelect}
                  />
                )}
              </Loaded>
            )}
          </Loaded>
        )}
      </Loaded>
    </Frame>
  )
}

function Summary({
  works,
  slots,
  dismissed,
  onSelect,
}: {
  works: ScoredWork[]
  slots: ScheduledRelease[]
  dismissed: Dismissal[]
  onSelect: Props['onSelect']
}) {
  const { t } = useTranslation()
  const profile = useProfile()
  // How many wait to be laid out, for a month short of its rhythm to say.
  // Not awaited: the board stands without it, and the line arrives after.
  const queue = useQuery(queries.releaseQueue())
  // The board's own lines, for the ones whose day has come (v0.105).
  const lines = useQuery(queries.focusNotes())

  const hide = useAppMutation({
    mutationFn: (finding: Finding) => dismissFinding(dismissalKey(finding)),
    refresh: refresh.focus,
  })

  const unhide = useAppMutation({
    mutationFn: (row: Dismissal) =>
      restoreFinding({ kind: row.kind, work_id: row.work_id, complaint: row.complaint }),
    refresh: refresh.focus,
  })

  const [editing, setEditing] = useState(false)
  const { reset } = usePanels()

  // Read once per render against the user's own day: the backend knows only
  // UTC, and after sunset at a negative offset that is already tomorrow.
  const day = today()
  const plans = useQuery(queries.workPlans())
  // Asked only where releases stand in playlists at all (v0.252).
  const gathers = { enabled: hasPlaylists(profile.config) }
  const playlists = useQuery({ ...queries.playlists(), ...gathers })
  const unsorted = useQuery({ ...queries.unsortedReleases(), ...gathers })
  const channels = useQuery({ ...queries.channelPlaylists(), ...gathers })
  // Each plugin is started to say what it is: not for a space that has read
  // no channel through one.
  const apart = channels.data?.some((one) => one.apart.length > 0) === true
  const plugins = useQuery({ ...queries.plugins(), enabled: apart })
  // The old works the month asks to be scored again (v1.39).
  const judged = profile.config.work_kinds.filter((kind) => (kind.axes?.length ?? 0) > 0)
  const again = useQueries({ queries: judged.map((kind) => queries.calibration(kind.key, day)) })
  const summary = summarise(slots, day)
  const making = inHand(works, slots, profile.config)
  const standing = visible(
    [
      ...findings(works, slots, profile.config, day),
      // Said once the queue is known: "none wait" while it is on its way
      // would be a sentence that is not true.
      ...(queue.data === undefined
        ? []
        : rhythmGaps(slots, queue.data.length, profile.config.rhythm, day)),
      // What a month is short of by tier or by kind, beside how many it is
      // short of altogether.
      ...rhythmGoals(slots, profile.config, day),
      ...linesDue(lines.data ?? [], day),
      ...scoresAgain(
        judged.map((kind, at) => ({
          kind,
          left: (again[at]?.data?.works ?? []).filter((work) => work.was_and_is === undefined)
            .length,
        })),
        day,
      ),
      // Planned slots whose time has come (v0.138).
      ...plansDue(
        plans.data ?? [],
        new Map(works.map((work) => [work.work_id, work.title])),
        profile.config.rhythm?.plan_lead_days ?? 7,
        day,
      ),
      ...playlistFindings(playlists.data ?? [], unsorted.data ?? []),
      ...channelFindings(channels.data ?? [], publishersOf(profile.config, plugins.data ?? [])),
    ],
    dismissed,
  )
  const beside = aside(standing)

  // Whether there is anything to say, apart from whether its panel stands:
  // "nothing is booked" over a week that was only taken off the screen would
  // not be true.
  const quiet = isQuiet(summary) && making.length === 0
  const held = new Map(making.map((one) => [kindPanel(one.kind.key), one]))
  const drawn = (id: string) => (id === WEEK ? !isQuiet(summary) : held.has(id))
  const noPanels = !panelsOf(profile.config, 'lead').some(({ id }) => drawn(id))
  // Both columns keep their place on the entry of the history (v0.194).
  const keptLead = useKeptScroll('dashboard.lead')
  const keptSide = useKeptScroll('dashboard.side')

  const sidePanel = (id: SidePanel) => {
    switch (id) {
      case 'recent':
        return <RecentWidget onSelect={onSelect} />
      case 'running':
        return <RunningWidget works={works} onSelect={onSelect} />
      case 'findings':
        return (
          <FindingsWidget
            findings={beside}
            putAway={dismissed}
            onSelect={onSelect}
            onDismiss={(finding) => hide.mutate(finding)}
            onRestore={(row) => unhide.mutate(row)}
            dismissing={hide.isPending}
          />
        )
      case 'notes':
        return <NotesWidget onSelect={onSelect} />
      case 'since':
        return <SinceWidget />
      case 'comments':
        return <CommentsWidget works={works} />
      case 'numbers':
        return <NumbersWidget slots={slots} onSelect={onSelect} />
      case 'rhythm':
        return <RhythmWidget slots={slots} />
      case 'works':
        return <WorksWidget works={works} />
      case 'quotas':
        return <QuotaWidget />
      case 'worked':
        return <WorkedWidget />
    }
  }

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2">
      <div className="flex min-h-7 items-center gap-2">
        {editing && <p className="min-w-0 truncate text-sm text-dim">{t('dashboard.setUpHint')}</p>}
        <span className="ml-auto flex shrink-0 items-center gap-1.5">
          {editing && profile.config.dashboard != null && (
            <Button size="sm" variant="ghost" onClick={reset}>
              <RotateCcw aria-hidden />
              {t('dashboard.asShipped')}
            </Button>
          )}
          <Button
            size="sm"
            variant={editing ? 'primary' : 'ghost'}
            aria-pressed={editing}
            onClick={() => setEditing(!editing)}
          >
            {editing ? <Check aria-hidden /> : <SlidersHorizontal aria-hidden />}
            {t(editing ? 'dashboard.setUpDone' : 'dashboard.setUp')}
          </Button>
        </span>
      </div>
      <div className="grid min-h-0 min-w-0 flex-1 grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] grid-rows-1 gap-2.5">
        <Pane label={t('dashboard.lead')} bodyClassName="p-3" viewportRef={keptLead}>
          {!editing &&
            noPanels &&
            (!quiet ? (
              <EmptyState
                plain
                title={t('dashboard.noPanelsTitle')}
                body={t('dashboard.noPanelsBody')}
              />
            ) : standing.length === 0 ? (
              <EmptyState title={t('dashboard.quietTitle')} body={t('dashboard.quietBody')} />
            ) : (
              <EmptyState
                plain
                title={t('dashboard.noWorkTitle')}
                body={t('dashboard.noWorkBody')}
              />
            ))}
          <PanelColumn
            column="lead"
            editing={editing}
            drawn={drawn}
            className="grid grid-cols-2 gap-3"
          >
            {({ id, view }, change) => {
              if (id === WEEK) return <WeekPanel summary={summary} onSelect={onSelect} />
              const kind = profile.config.work_kinds.find((one) => kindPanel(one.key) === id)
              return (
                kind !== undefined && (
                  <InHand
                    kind={kind}
                    works={held.get(id)?.works ?? []}
                    view={view}
                    onView={(next) => change({ view: next })}
                    onSelect={onSelect}
                  />
                )
              )
            }}
          </PanelColumn>
        </Pane>

        {/* The column is the window's height, and its lists share it: a row
            each, as tall as its list up to an equal share of what is left -
            a short list stands whole, a long one takes the rest and scrolls
            inside (`Widget`'s `scroll`). The figures take what they need. The
            column scrolls below the height where every list still shows a few
            lines, and while it is being set up, when each stands as tall as
            it is. */}
        <Scroll label={t('dashboard.side')} bound viewportRef={keptSide}>
          <PanelColumn
            column="side"
            editing={editing}
            className={cn(
              'grid grid-cols-[minmax(0,1fr)] content-start gap-2.5 [&>*]:col-span-1',
              !editing && 'h-[100cqh] min-h-136 auto-rows-[minmax(0,max-content)]',
            )}
          >
            {({ id }) => sidePanel(id as SidePanel)}
          </PanelColumn>
        </Scroll>
      </div>
    </div>
  )
}

/**
 * The week, and what its days ask: the plans whose day has passed, and - when
 * the week is empty - what comes after it.
 */
function WeekPanel({ summary, onSelect }: { summary: Dashboard; onSelect: Props['onSelect'] }) {
  const { t } = useTranslation()
  const { week, overdue, nearest } = summary
  return (
    <LeadPanel
      icon={<CalendarDays aria-hidden className="size-3.5 shrink-0" />}
      title={t('dashboard.week')}
      count={t('dashboard.weekCount', { count: week.length })}
    >
      {/* Out to the panel's edges. */}
      {week.length > 0 && (
        <div className="-mx-3 divide-y divide-line overflow-hidden border-t border-line ring-in last:-mb-3 last:rounded-b-lg">
          {week.map((entry) => (
            <WeekRow key={entry.release.id} entry={entry} onSelect={onSelect} />
          ))}
        </div>
      )}

      {/* What comes after a week with nothing in it. A week that has something
          has said the nearest already, and the same four stood here again. */}
      {week.length === 0 && nearest.length > 0 && (
        <section className="flex flex-col gap-2">
          <SectionLabel>{t('dashboard.shortlist')}</SectionLabel>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-2.5">
            {nearest.map((slot) => (
              <SlotCard key={slot.release.id} slot={slot} onSelect={onSelect} />
            ))}
          </div>
        </section>
      )}

      {overdue.length > 0 && <Overdue slots={overdue} />}
    </LeadPanel>
  )
}
