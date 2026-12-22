import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { AlertTriangle, CalendarDays } from 'lucide-react'
import { dismissFinding, restoreFinding } from '@/lib/api/focus'
import type { Dismissal, ScheduledRelease, ScoredWork } from '@/lib/api/types'
import { aside, decide, isQuiet, summarise } from '@/lib/dashboard'
import {
  dismissalKey,
  findings,
  linesDue,
  plansDue,
  rhythmGaps,
  rhythmGoals,
  visible,
  type Finding,
} from '@/lib/findings'
import { today } from '@/lib/month'
import { channelFindings } from '@/lib/channelApart'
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
import { Panel, SectionLabel, panelVariants } from '@/components/ui/panel'
import { SkeletonList } from '@/components/ui/skeleton'
import { Frame, Pane } from '@/components/ui/frame'
import { Scroll } from '@/components/Scroll'
import { Loaded } from '@/components/Loaded'
import { DecisionRow } from '@/features/dashboard/DecisionRow'
import { FindingsWidget } from '@/features/dashboard/FindingsWidget'
import { NotesWidget } from '@/features/dashboard/NotesWidget'
import { Overdue } from '@/features/dashboard/Overdue'
import { QuotaWidget } from '@/features/dashboard/QuotaWidget'
import { RecentWorks } from '@/features/dashboard/RecentWorks'
import { RunningWidget } from '@/features/dashboard/RunningWidget'
import { SinceWidget } from '@/features/dashboard/SinceWidget'
import { SlotCard } from '@/features/dashboard/SlotCard'
import { WeekRow } from '@/features/dashboard/WeekRow'
import { WorkedWidget } from '@/features/dashboard/WorkedWidget'
import { WorksWidget } from '@/features/dashboard/WorksWidget'
import { useEntryState, useKeptScroll } from '@/lib/trail'

interface Props {
  onSelect: (workId: string, tab?: string) => void
}

/** How many decisions are drawn before the rest are asked for: the most
 *  pressing, since they stand in that order. */
const FIRST = 6

/**
 * The first screen: what needs a decision, what goes out this week, and what
 * the workspace is doing - in two columns that each scroll on their own.
 *
 * The lead column is the day's business: the week's slots, the plans whose day
 * has passed, the decisions with the one move that settles each, the work
 * nothing has judged, and the nearest slots. The side column is the state of things: the catalogue in
 * figures, the assistant's running tasks and batches, what the plugins'
 * services were spent this month, what the workspace noticed, the person's
 * own lines, and what happened since they last looked.
 *
 * It asks no questions of its own about the work — the catalogue's rows and
 * the calendar's slots are the same two queries the other screens make, read
 * a third way. A dashboard with a query of its own would be a second place for
 * "is this ready" to be decided, and the two would drift apart.
 *
 * Everything here is a way into something else. Nothing on this screen changes
 * the work: it is a place to look before deciding where to go - but for the
 * plans whose day has passed, which are answered here, together (`Overdue`).
 */
export function DashboardView({ onSelect }: Props) {
  const works = useQuery(queries.catalogue())
  const slots = useQuery(queries.calendar())
  // Awaited with the other two: the decisions are drawn from findings, and a
  // row the person has already put away must not flash up while their
  // answer is on its way.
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
  const summary = summarise(works, slots, day, profile.config)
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
      // Planned slots whose time has come (v0.138).
      ...plansDue(
        plans.data ?? [],
        new Map(works.map((work) => [work.work_id, work.title])),
        profile.config.rhythm?.plan_lead_days ?? 7,
        day,
      ),
      ...playlistFindings(playlists.data ?? [], unsorted.data ?? [], profile.config, day),
      ...channelFindings(channels.data ?? [], publishersOf(profile.config, plugins.data ?? [])),
    ],
    dismissed,
  )
  const decisions = decide(summary, standing, works, profile.config)
  const beside = aside(standing, decisions)

  // A finding can outlive every section of the lead column — a scored, booked
  // work whose draft moved after the score, dated beyond the week, shows only
  // beside it. Claiming nothing is waiting while one stands would be a lie the
  // screen tells confidently, which is worse than a busy screen.
  const leadIsEmpty = isQuiet(summary) && decisions.length === 0
  // Both columns keep their place on the entry of the history (v0.194).
  const keptLead = useKeptScroll('dashboard.lead')
  const keptSide = useKeptScroll('dashboard.side')
  const [everything, setEverything] = useEntryState('dashboard.decisions', false)

  return (
    <div className="grid min-h-0 min-w-0 flex-1 grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] grid-rows-1 gap-2.5">
      <Pane
        label={t('dashboard.lead')}
        bodyClassName="flex flex-col gap-4 p-3"
        viewportRef={keptLead}
      >
        <RecentWorks onSelect={onSelect} />

        {leadIsEmpty &&
          (standing.length === 0 ? (
            <EmptyState title={t('dashboard.quietTitle')} body={t('dashboard.quietBody')} />
          ) : (
            <EmptyState
              plain
              title={t('dashboard.noDecisionsTitle')}
              body={t('dashboard.noDecisionsBody')}
            />
          ))}

        {/* The week before what waits (v0.239): it is the same handful every day, and what
            is most often looked for here. Under the decisions it was four
            screens down. */}
        {summary.week.length > 0 && (
          <section className="flex flex-col gap-2">
            <SectionLabel>
              <CalendarDays aria-hidden className="size-3.5" />
              {t('dashboard.week')}
              <span className="font-mono text-xs tracking-normal normal-case text-dim">
                {t('dashboard.weekCount', { count: summary.week.length })}
              </span>
            </SectionLabel>
            {/* `overflow-hidden`: the rows' hover tint stops at the panel's
                rounded corners rather than bulging past them. */}
            <Panel className="divide-y divide-line overflow-hidden ring-in">
              {summary.week.map((entry) => (
                <WeekRow key={entry.release.id} entry={entry} onSelect={onSelect} />
              ))}
            </Panel>
          </section>
        )}

        {summary.overdue.length > 0 && <Overdue slots={summary.overdue} />}

        {decisions.length > 0 && (
          <section className="flex flex-col gap-2">
            <SectionLabel>
              <AlertTriangle aria-hidden className="size-3.5" />
              {t('dashboard.decisions')}
              <span className="font-mono text-xs tracking-normal normal-case text-dim">
                {t('dashboard.decisionsCount', { count: decisions.length })}
              </span>
            </SectionLabel>
            <ul className={cn(panelVariants(), 'overflow-hidden ring-in')}>
              {decisions.slice(0, everything ? undefined : FIRST).map((decision) => (
                <DecisionRow
                  key={decision.key}
                  decision={decision}
                  onSelect={onSelect}
                  dismissing={hide.isPending}
                  onDismiss={
                    decision.kind === 'finding' ? () => hide.mutate(decision.finding) : undefined
                  }
                />
              ))}
            </ul>
            {decisions.length > FIRST && (
              <Button
                variant="ghost"
                size="xs"
                className="self-start"
                aria-expanded={everything}
                onClick={() => setEverything(!everything)}
              >
                {everything
                  ? t('dashboard.decisionsFewer')
                  : t('dashboard.decisionsMore', { count: decisions.length - FIRST })}
              </Button>
            )}
          </section>
        )}

        {summary.unscored.length > 0 && (
          <section className="flex flex-col gap-2">
            <SectionLabel>{t('dashboard.unscored')}</SectionLabel>
            <div className="flex flex-wrap gap-1.5">
              {summary.unscored.map((work) => (
                // Dashed, the mockup's `.chip.dash`: a work waiting for the
                // judgement that would give it a place in the lists above.
                <Button
                  key={work.work_id}
                  variant="ghost"
                  size="xs"
                  className="rounded-full border-dashed"
                  onClick={() => onSelect(work.work_id, 'score')}
                >
                  {work.title}
                </Button>
              ))}
            </div>
          </section>
        )}

        {/* What comes after a week with nothing in it. A week that has something
            has said the nearest already, and the same four stood here again. */}
        {summary.week.length === 0 && summary.nearest.length > 0 && (
          <section className="flex flex-col gap-2">
            <SectionLabel>{t('dashboard.shortlist')}</SectionLabel>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-2.5">
              {summary.nearest.map((slot) => (
                <SlotCard key={slot.release.id} slot={slot} onSelect={onSelect} />
              ))}
            </div>
          </section>
        )}
      </Pane>

      {/* The column is the window's height, and its lists share it: a row
          each, as tall as its list up to an equal share of what is left -
          a short list stands whole, a long one takes the rest and scrolls
          inside (`Widget`'s `scroll`). The figures take what they need. The
          column scrolls only below the height where every list still shows
          a few lines. */}
      <Scroll
        label={t('dashboard.side')}
        bound
        viewportRef={keptSide}
        contentClassName="grid h-[100cqh] min-h-136 grid-rows-[auto] auto-rows-[minmax(0,max-content)] content-start gap-2.5"
      >
        <WorksWidget works={works} />
        <RunningWidget works={works} onSelect={onSelect} />
        <QuotaWidget />
        <WorkedWidget />
        <FindingsWidget
          findings={beside}
          putAway={dismissed}
          onSelect={onSelect}
          onDismiss={(finding) => hide.mutate(finding)}
          onRestore={(row) => unhide.mutate(row)}
          dismissing={hide.isPending}
        />
        <NotesWidget onSelect={onSelect} />
        <SinceWidget />
      </Scroll>
    </div>
  )
}
