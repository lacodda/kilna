import { WorkPlanEditor, type PlanShown } from '@/features/calendar/WorkPlanEditor'
import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { useLocation } from 'react-router'
import type {
  ImportProblem,
  Placement,
  ScheduledRelease,
  ShiftPlan,
  TimeOff,
} from '@/lib/api/types'
import { open, save } from '@tauri-apps/plugin-dialog'
import { CalendarCheck2, ChevronLeft, ChevronRight } from 'lucide-react'
import { writeTextFile } from '@/lib/api/data'
import { readPlanImport } from '@/lib/api/releases'
import { calendarIcs, monthMarkdown } from '@/lib/calendarFiles'
import { queries } from '@/lib/query/queries'
import { CarriedLabel } from '@/components/CarriedLabel'
import { useCommands } from '@/components/ui/commands'
import { Frame, ListDetail } from '@/components/ui/frame'
import { Loaded } from '@/components/Loaded'
import { AgendaList } from '@/features/calendar/AgendaList'
import { CalendarDialogs, type CalendarDialog } from '@/features/calendar/CalendarDialogs'
import { CalendarHead } from '@/features/calendar/CalendarHead'
import { LayoutPreview } from '@/features/calendar/LayoutPreview'
import { DayGrid } from '@/features/calendar/DayGrid'
import { MonthSkeleton } from '@/features/calendar/MonthSkeleton'
import { QueuePane, type PaneSource } from '@/features/calendar/QueuePane'
import { ShiftPreview } from '@/features/calendar/ShiftPreview'
import { useCalendarActions } from '@/features/calendar/useCalendarActions'
import {
  QUEUE,
  carriedPlan,
  carriedWork,
  carryWork,
  useCalendarDrag,
} from '@/features/calendar/useCalendarDrag'
import { QuotaReportDialog } from '@/features/canon/QuotaReportDialog'
import { PlanPeriodDialog } from '@/features/calendar/PlanPeriodDialog'
import { calendarOrder, filterByKind, filterGhosts, type KindFilter } from '@/lib/calendarFilter'
import { loadLayout, saveLayout, type CalendarLayout } from '@/lib/calendarLayout'
import {
  daysOf,
  inPeriod,
  loadView,
  periodOf,
  ribbonDays,
  ribbonMiddle,
  ribbonTop,
  saveView,
  stepAnchor,
  stillAsked,
  weekStart,
  type CalendarView as View,
} from '@/lib/calendarPeriod'
import { useCalendarScroll } from '@/lib/calendarScroll'
import { comingOut } from '@/lib/comingOut'
import { formatYearMonth } from '@/lib/format'
import { publishersOf, queueOf, type Publisher } from '@/lib/publishers'
import { ghostsOf, shiftGhostsOf, type Ghost } from '@/lib/layout'
import { addDays, isDay, today } from '@/lib/month'
import { planShown } from '@/lib/unplanned'
import { batchable } from '@/lib/releaseFields'
import { closedDays } from '@/lib/timeOff'
import { say } from '@/lib/toast'
import { hasDoors, useProfile, vocabularyOf } from '@/lib/useProfile'
import { useEntryState, useListOrder } from '@/lib/trail'
import { useLastingState } from '@/lib/lasting'
import { isBoolean, isStringOrNull, oneOf } from '@/lib/spaceStore'

interface Props {
  onSelect: (workId: string, tab?: string) => void
}

/**
 * A plan waiting for an answer: the auto-layout's placements for the queue,
 * or a shift's moves for what is already booked. One at a time - each is a
 * picture of the calendar, and two pictures over one month answer nothing.
 */
type Preview =
  | { kind: 'layout'; placements: Placement[]; problems?: ImportProblem[] }
  | { kind: 'shift'; plan: ShiftPlan; from: string; days: number }
  | null

/**
 * The queue feeds the calendar: the plan on the left, what can still be
 * given a day on the right, one head across both. A day holds as many
 * releases as are put on it; dropping onto a taken day says who is there,
 * and does not push back. A release carried off the calendar onto the queue
 * goes back into it.
 *
 * Since v0.96 the plan is looked at three ways - the month, a week, an agenda
 * of the month - around one day the screen holds (`lib/calendarPeriod`); some
 * days are closed (time off) and the layout steps over them; the booked plan
 * can be shifted, and a period's dates kept, in one gesture each; and the
 * pane beside it lists the works with nothing planned, to carry onto a day.
 *
 * This file is the screen's state and how its parts are joined. The parts
 * are their own files: the head (`CalendarHead`), the pane (`QueuePane`), the
 * days (`DayGrid` on dowel's BigCalendar for the month and the week,
 * `AgendaList` for the agenda), the
 * dialogs (`CalendarDialogs`), the writes (`useCalendarActions`) and the
 * carried chip (`useCalendarDrag`).
 */
export function CalendarView({ onSelect }: Props) {
  const { t, i18n } = useTranslation()
  const profile = useProfile()
  // What is waiting for a day: a queued release's id, or a work's.
  const [picked, setPicked] = useState<string | null>(null)
  // The day the screen is on. The views show its month or its week.
  // The day, the pane and the filters last (v0.195), a restart included
  // (v0.245): the calendar come to again - back from a work, from the rail,
  // the next morning - stands on the month it was left on, as it was left. A finding that names a month
  // still opens the calendar on it (v0.104), and Today is the way to now.
  const location = useLocation()
  const named = (location.state as { day?: string } | null)?.day
  const [anchor, setAnchor] = useLastingState('calendar.anchor', isDay, today, stillAsked)
  // A month named on the way in is taken once, by the entry it made: the
  // way back to that entry finds the month it was left on, not the named one.
  const [taken, setTaken] = useEntryState('calendar.named', false)
  if (named !== undefined && !taken) {
    setTaken(true)
    if (named !== anchor) setAnchor(named)
  }
  const [view, setView] = useState<View>(loadView)
  // The month as a ribbon of weeks (v1.1), where the wheel is set to draw one:
  // the Monday it was scrolled to, which counts for as long as the anchor is
  // the day it is about (`ribbonTop`).
  const { scroll } = useCalendarScroll()
  const [scrolled, setScrolled] = useLastingState('calendar.ribbon', isStringOrNull, null)
  const ribbon = view === 'month' && scroll === 'ribbon' ? ribbonTop(anchor, scrolled) : undefined
  /** Go to a day's month, from its first week. */
  const goTo = (day: string) => {
    setScrolled(null)
    setAnchor(day)
  }
  const scrollTo = (day: string) => {
    const top = weekStart(day)
    setScrolled(top)
    setAnchor(ribbonMiddle(top))
  }
  const [source, setSource] = useLastingState<PaneSource>(
    'calendar.source',
    oneOf('queue', 'plans', 'works'),
    'queue',
  )
  // Which kinds the calendar is showing. The pane is deliberately not
  // filtered with it (`QueuePane`).
  const [kind, setKind] = useLastingState<KindFilter>('calendar.kind', isStringOrNull, null)
  // The planned slots of works (v0.138): drawn unless the chip says not.
  const workPlans = useQuery(queries.workPlans())
  const [showPlans, setShowPlans] = useLastingState('calendar.plans', isBoolean, true)
  const [openPlan, setOpenPlan] = useState<PlanShown | null>(null)
  // How much of the screen the calendar gets. Named for the width rather
  // than the layout because the auto-layout's plan is a layout too, and two
  // different things under one word is how the wrong one gets read. Loaded
  // once: it is a standing choice, not something to rediscover every visit.
  const [width, setWidth] = useState<CalendarLayout>(loadLayout)
  // The plan being previewed. Approving books exactly this; any other
  // calendar change makes it a picture of the past, so settling clears it.
  const [preview, setPreview] = useState<Preview>(null)
  // The dialog open, and on what - by id, not by row: holding the row would
  // freeze it at the moment it was opened.
  const [dialog, setDialog] = useState<CalendarDialog>(null)
  // The month on screen checked against the space's rules (v0.151).
  const [checkingMonth, setCheckingMonth] = useState(false)
  // A period laid out ahead (v0.152).
  const [planningPeriod, setPlanningPeriod] = useState(false)

  const slots = useQuery(queries.calendar())
  const queued = useQuery(queries.releaseQueue())
  const works = useQuery(queries.catalogue())
  const timeOff = useQuery(queries.timeOff())
  // The order a card opened from a chip walks to its neighbours in (v0.196):
  // what the month shows - the kind chosen above it, the planned slots while
  // they are on - day by day.
  useListOrder(
    'calendar',
    useMemo(
      () =>
        calendarOrder(
          filterByKind(slots.data ?? [], kind),
          showPlans ? (workPlans.data ?? []) : [],
        ),
      [slots.data, kind, showPlans, workPlans.data],
    ),
  )

  const actions = useCalendarActions({
    onChanged: () => setPreview(null),
    // Jumping to the plan's first day is what makes the ghosts visible at
    // all when the queue lands beyond the period on screen.
    onPlanned: (placements) => {
      setPreview({ kind: 'layout', placements })
      const first = placements[0]
      if (first !== undefined) setAnchor(first.date)
    },
    onShiftPlanned: (plan, from, days) => {
      setDialog((current) => (current?.kind === 'shift' ? null : current))
      if (plan.moves.length === 0) {
        say.info(t('shift.nothing', { from }))
        return
      }
      setPreview({ kind: 'shift', plan, from, days })
      const first = plan.moves[0]
      if (first !== undefined && !inPeriod(first.to, periodOf(view, anchor))) {
        setAnchor(first.to)
      }
    },
    onClaimed: () => {
      setPicked(null)
      setDialog((current) => (current?.kind === 'fill' ? null : current))
    },
    onDayFilled: () => {
      setPicked(null)
      setDialog((current) => (current?.kind === 'fill' ? null : current))
    },
  })

  /** The month on screen as a Markdown table, saved where the person picks. */
  const exportMonth = async () => {
    const month = anchor.slice(0, 7)
    const path = await save({
      defaultPath: `plan-${month}.md`,
      filters: [{ name: 'Markdown', extensions: ['md'] }],
    })
    if (path === null) return
    const text = monthMarkdown(
      slots.data ?? [],
      month,
      profile.config,
      {
        date: t('calendar.files.date'),
        time: t('calendar.files.time'),
        work: t('calendar.files.work'),
        kind: t('calendar.files.kind'),
        door: t('calendar.files.door'),
        status: t('calendar.files.status'),
        link: t('calendar.files.link'),
        statusOf: (status) =>
          status === 'released' ? t('calendar.files.released') : t('calendar.files.planned'),
      },
      i18n.language,
    )
    await writeTextFile(path, text).then(
      () => say.ok(t('calendar.files.saved', { path })),
      (cause: unknown) => say.failed(cause),
    )
  }

  /** Every dated release as an iCalendar file, for a phone's calendar. */
  const exportIcs = async () => {
    const path = await save({
      defaultPath: 'kilna.ics',
      filters: [{ name: 'iCalendar', extensions: ['ics'] }],
    })
    if (path === null) return
    const text = calendarIcs(
      slots.data ?? [],
      profile.config,
      i18n.language,
      new Date().toISOString(),
    )
    await writeTextFile(path, text).then(
      () => say.ok(t('calendar.files.saved', { path })),
      (cause: unknown) => say.failed(cause),
    )
  }

  /** A plan read from a CSV file, drawn as the layout's ghosts: booked whole
      with one press, or not at all. */
  const importPlan = async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: 'CSV', extensions: ['csv', 'txt'] }],
    })
    if (path === null) return
    try {
      const plan = await readPlanImport(path)
      setPreview({ kind: 'layout', placements: plan.placements, problems: plan.problems })
      const first = plan.placements[0]
      if (first !== undefined) setAnchor(first.date)
    } catch (cause) {
      say.failed(cause)
    }
  }

  const waiting = useMemo(
    () => new Set((queued.data ?? []).map((entry) => entry.work_id)),
    [queued.data],
  )

  /** Book a work on a day - what the day's `+` does, and what carrying a work
   *  onto a day does. The release it has waiting for a day takes this one
   *  (v1.1); a work with none gets one of its first door, dated to it. */
  const fillDay = (workId: string, date: string, then?: (releaseId: string) => void) => {
    const waiting = queued.data?.find((entry) => entry.work_id === workId)
    if (waiting !== undefined) {
      actions.claim.mutate({ id: waiting.id, date }, { onSuccess: () => then?.(waiting.id) })
      return
    }
    const work = works.data?.find((row) => row.work_id === workId)
    const door =
      work === undefined ? undefined : vocabularyOf(profile.config, work.kind).release_kinds[0]
    if (work === undefined) {
      say.warn(t('calendar.noDoor', { title: '' }))
      return
    }
    if (door === undefined) {
      // A song goes out nowhere itself: it is planned on the day (v0.138).
      actions.planDay.mutate({ workId, date, title: work.title })
      return
    }
    actions.fillDay.mutate(
      { work_id: workId, kind: door.key, scheduled_at: date },
      { onSuccess: ({ id }) => then?.(id) },
    )
  }

  /** What is picked or carried: its name, the day it holds, and whether it is
   *  a release - or becomes one on the day - which can have gone out. */
  const heldAs = (id: string): { title: string; day: string | null; release: boolean } => {
    const workId = carriedWork(id) ?? carriedPlan(id)?.work
    if (workId !== undefined) {
      const work = works.data?.find((row) => row.work_id === workId)
      const slot = workPlans.data?.find((plan) => plan.id === carriedPlan(id)?.plan)
      return {
        title: work?.title ?? '',
        day: slot?.scheduled_at ?? null,
        release: slot === undefined && work !== undefined && hasDoors(profile.config, work.kind),
      }
    }
    const booked = slots.data?.find((entry) => entry.id === id)
    const release = booked ?? queued.data?.find((entry) => entry.id === id)
    return { title: release?.work_title ?? '', day: booked?.scheduled_at ?? null, release: true }
  }

  /** Write it on the day, and hand on the release that now stands there. */
  const place = (id: string, date: string, then?: (releaseId: string) => void) => {
    const work = carriedWork(id)
    const plan = carriedPlan(id)
    if (work !== null) fillDay(work, date, then)
    else if (plan !== null)
      actions.movePlan.mutate({ id: plan.plan, workId: plan.work, date, title: heldAs(id).title })
    else {
      const write =
        slots.data?.some((entry) => entry.id === id) === true ? actions.move : actions.claim
      write.mutate({ id, date }, { onSuccess: () => then?.(id) })
    }
  }

  /** Give whatever is picked or carried this day. */
  const land = (id: string, date: string) => {
    const held = heldAs(id)
    // Let go over the day it came from, a chip has not moved: nothing is
    // written, and no toast says it was.
    if (held.day === date) return
    // A day that has passed is asked about (v0.237): put there without a word,
    // a release was overdue the moment it landed.
    if (date < today()) {
      setDialog({ kind: 'past', id, date, title: held.title, release: held.release })
      return
    }
    place(id, date)
  }

  // Told to the agenda by a count rather than by the day: asked for twice in
  // one month, today is the same day both times.
  const [recalled, setRecalled] = useState(0)
  const toToday = () => {
    goTo(today())
    setRecalled((times) => times + 1)
  }
  // The keys of the month (v0.236). The agenda is a list, and scrolls by
  // them.
  const turns = view !== 'agenda'
  const unit = view === 'week' ? 'Week' : 'Month'
  useCommands([
    {
      id: 'calendar-earlier',
      label: t(`calendar.previous${unit}`),
      group: t('nav.calendar'),
      icon: <ChevronLeft aria-hidden />,
      keys: turns ? 'PageUp' : undefined,
      run: () => setAnchor((current) => stepAnchor(view, current, -1)),
    },
    {
      id: 'calendar-later',
      label: t(`calendar.next${unit}`),
      group: t('nav.calendar'),
      icon: <ChevronRight aria-hidden />,
      keys: turns ? 'PageDown' : undefined,
      run: () => setAnchor((current) => stepAnchor(view, current, 1)),
    },
    {
      id: 'calendar-today',
      label: t('calendar.toToday'),
      group: t('nav.calendar'),
      icon: <CalendarCheck2 aria-hidden />,
      keys: 'Home',
      run: toToday,
    },
  ])

  const drag = useCalendarDrag({
    onStep: (step) => setAnchor((current) => stepAnchor(view, current, step)),
    onMove: land,
    // Only what stands on a day comes off it: a queued release is in the
    // queue already, and a work has nothing to take off the calendar.
    onUnschedule: (id) => {
      const slot = carriedPlan(id)
      if (slot !== null) actions.removePlan.mutate(slot.plan)
      if (slots.data?.some((entry) => entry.id === id) === true) actions.unschedule.mutate(id)
    },
  })

  const period = periodOf(view, anchor)
  const days = ribbon === undefined ? daysOf(view, anchor) : ribbonDays(ribbon)
  const closed = closedDays(
    timeOff.data ?? [],
    days.map((day) => day.date),
  )

  // The planned releases of the period on screen: what the fields batch is
  // about. Read off the unfiltered calendar - a narrowed view is a way of
  // looking, not an instruction about which releases to write.
  const planned = batchable(
    (slots.data ?? []).filter(
      (entry) => entry.scheduled_at !== null && inPeriod(entry.scheduled_at, period),
    ),
  )

  // The plan on screen, as ghosts by day: where the queue would land, or
  // where a shift would put what is booked. Filtered with the chips, so a
  // narrowed view does not draw a plan it is not showing; booking still
  // applies every move - the filter is a view, not an instruction.
  const ghostsFor = (data: readonly ScheduledRelease[]): Map<string, Ghost[]> | undefined => {
    if (preview === null) return undefined
    const ghosts =
      preview.kind === 'layout'
        ? ghostsOf(preview.placements, queued.data ?? [])
        : shiftGhostsOf(preview.plan.moves, data)
    return filterGhosts(ghosts, kind)
  }

  // What a carried row of the pane is, said beside the pointer: a row is the
  // width of the pane, and drawn whole it would cover the days it is for.
  const carriedTitle = (() => {
    const id = drag.dragging?.id
    if (id === undefined) return null
    if (carriedWork(id) !== null || carriedPlan(id) !== null) return heldAs(id).title
    if (slots.data?.some((entry) => entry.id === id) === true) return null
    return queued.data?.find((entry) => entry.id === id)?.work_title ?? null
  })()

  // The plugins the profile's doors go out through (v0.226): the period
  // put out through each, and its releases found on its platform.
  const plugins = useQuery(queries.plugins())
  const publishers = publishersOf(profile.config, plugins.data ?? [])
  const putOutThrough = (publisher: Publisher) =>
    setDialog({
      kind: 'queue',
      publisher,
      releases: queueOf(slots.data ?? [], period, today(), publisher.executable, profile.config),
    })

  /** What goes out in the coming days, put out by hand (v0.180). */
  const putOut = () => {
    const workIds = comingOut(slots.data ?? [], today())
    if (workIds.length === 0) {
      say.info(t('studio.comingNone'))
      return
    }
    setDialog({ kind: 'putOut', workIds })
  }

  const onTimeOff = (date: string, span: TimeOff | null) =>
    setDialog({
      kind: 'timeOff',
      start: span === null ? { day: date } : { editing: span.id },
    })
  const onShiftFrom = (date: string) => setDialog({ kind: 'shift', start: { from: date, days: 7 } })

  // The grid holds the height it is given at every window width, and its
  // weeks share it; nothing on this screen scrolls but the pane's list and
  // the agenda.
  const plan = (
    <Loaded query={slots} fill skeleton={<MonthSkeleton />}>
      {(data) => {
        const lead = profile.config.rhythm?.plan_lead_days ?? 7
        const now = today()
        const byDay = new Map<string, { shown: PlanShown; due: boolean }[]>()
        for (const plan of showPlans ? (workPlans.data ?? []) : []) {
          const row = works.data?.find((one) => one.work_id === plan.work_id)
          if (row === undefined) continue
          const shown = planShown(plan, row)
          const due = addDays(plan.scheduled_at, -Math.max(1, lead)) <= now
          byDay.set(plan.scheduled_at, [...(byDay.get(plan.scheduled_at) ?? []), { shown, due }])
        }
        // A chip opens its work, on the Overview where the release's form
        // and the work's plan already are (v0.195); the form of its own, over
        // the month, is the chip's menu.
        const openWorkOf = (workId: string) => onSelect(workId, 'overview')
        const shared = {
          plans: byDay,
          onOpenPlan: (shown: PlanShown) => openWorkOf(shown.plan.work_id),
          onEditPlan: setOpenPlan,
          slots: filterByKind(data, kind),
          ghosts: ghostsFor(data),
          closed,
          // Something is waiting for a date: the days become a way to pick
          // one, rather than a picture of what is booked.
          claimingId: picked,
          onPickDay: (date: string) => {
            if (picked !== null) land(picked, date)
          },
          onOpenRelease: (id: string) => {
            const slot = data.find((one) => one.id === id)
            if (slot !== undefined) openWorkOf(slot.work_id)
          },
          onEditRelease: (id: string) => setDialog({ kind: 'edit', releaseId: id }),
          onAddOn: (date: string) => setDialog({ kind: 'fill', date }),
          onTimeOff,
          onShiftFrom,
          dragging: drag.dragging,
          onGrab: drag.begin,
          over: drag.over,
        }
        if (view === 'agenda') {
          return <AgendaList days={days} recalled={recalled} target={drag.target} {...shared} />
        }
        return (
          <DayGrid
            view={view}
            anchor={anchor}
            onAnchorChange={ribbon === undefined ? setAnchor : scrollTo}
            ribbon={ribbon}
            onTurn={(step) => {
              if (ribbon === undefined) setAnchor((current) => stepAnchor(view, current, step))
              else scrollTo(addDays(ribbon, 7 * step))
            }}
            gridRef={drag.gridRef}
            pointer={drag.days}
            {...shared}
          />
        )
      }}
    </Loaded>
  )

  const carrying = drag.dragging !== null
  // A booked release in the air can go back to the queue; a row from the
  // pane is already off the calendar.
  const carryingBooked =
    carrying && slots.data?.some((entry) => entry.id === drag.dragging?.id) === true

  return (
    <Frame
      head={
        <div className="flex w-full flex-col gap-2.5">
          <CalendarHead
            view={view}
            onViewChange={(next) => {
              setView(next)
              saveView(next)
            }}
            anchor={anchor}
            onAnchorChange={goTo}
            onToday={toToday}
            todayShown={
              ribbon === undefined
                ? inPeriod(today(), period)
                : days.some((day) => day.date === today())
            }
            slots={slots.data ?? []}
            kind={kind}
            onKindChange={setKind}
            plans={workPlans.data?.length ?? 0}
            showPlans={showPlans}
            onShowPlans={setShowPlans}
            planned={planned.length}
            onFillFields={() => setDialog({ kind: 'fields' })}
            fillingFields={actions.fillFields.isPending}
            onTimeOff={() => setDialog({ kind: 'timeOff', start: {} })}
            onShift={() => onShiftFrom(today())}
            onPinPeriod={(pinned) => actions.pinPeriod.mutate({ ...period, pinned })}
            onExportMonth={() => void exportMonth()}
            onExportIcs={() => void exportIcs()}
            onImportPlan={() => void importPlan()}
            onCheckQuotas={() => setCheckingMonth(true)}
            onPlanPeriod={() => setPlanningPeriod(true)}
            onPutOut={putOut}
            publishers={publishers}
            onPutOutThrough={putOutThrough}
            onFindLinks={(publisher) => setDialog({ kind: 'links', publisher })}
            onAvailability={(publisher) => setDialog({ kind: 'availability', publisher })}
            onPins={(publisher) => setDialog({ kind: 'pins', publisher })}
            pinning={actions.pinPeriod.isPending}
            width={width}
            onWidthChange={(next) => {
              setWidth(next)
              saveLayout(next)
            }}
            // With the pane hidden, the head is the one place left to take
            // a release back.
            drop={
              width === 'full' && carryingBooked
                ? { over: drag.over === QUEUE, target: drag.target(QUEUE) }
                : undefined
            }
          />
          {preview?.kind === 'layout' && (
            <LayoutPreview
              placements={preview.placements}
              problems={preview.problems}
              onCancel={() => setPreview(null)}
              onBook={() => actions.book.mutate(preview.placements)}
              booking={actions.book.isPending}
            />
          )}
          {preview?.kind === 'shift' && (
            <ShiftPreview
              plan={preview.plan}
              from={preview.from}
              days={preview.days}
              onCancel={() => setPreview(null)}
              onShift={() => actions.shift.mutate(preview.plan.moves)}
              shifting={actions.shift.isPending}
            />
          )}
        </div>
      }
    >
      {/* Hidden entirely in the full-width layout rather than collapsed: a
          narrow strip of it would still take the width the calendar is being
          given. Claiming a slot from the pane goes with it - that is what the
          layout is for, and the toggle is one click away. */}
      {width === 'full' ? (
        plan
      ) : (
        <ListDetail
          open
          side="end"
          detail={plan}
          list={
            <QueuePane
              queued={queued}
              works={works}
              plans={workPlans.data ?? []}
              onOpenPlan={setOpenPlan}
              source={source}
              onSourceChange={setSource}
              picked={picked}
              onPick={setPicked}
              onClaim={land}
              claiming={
                actions.claim.isPending || actions.fillDay.isPending || actions.planDay.isPending
              }
              onLayOut={preview === null ? () => actions.preview.mutate() : undefined}
              layingOut={actions.preview.isPending}
              onGrab={drag.begin}
              carrying={carryingBooked}
              over={drag.over === QUEUE}
              target={drag.target(QUEUE)}
            />
          }
        />
      )}

      {drag.dragging !== null && carriedTitle !== null && (
        <CarriedLabel pointer={drag.dragging.pointer} label={carriedTitle} />
      )}

      <WorkPlanEditor
        shown={
          openPlan === null
            ? null
            : {
                ...openPlan,
                plan: workPlans.data?.find((one) => one.id === openPlan.plan.id) ?? openPlan.plan,
              }
        }
        onOpenChange={(open) => {
          if (!open) setOpenPlan(null)
        }}
        onOpenWork={(workId) => {
          setOpenPlan(null)
          onSelect(workId)
        }}
        onRemove={(id) => actions.removePlan.mutate(id)}
      />
      <CalendarDialogs
        dialog={dialog}
        onDialog={setDialog}
        slots={slots.data ?? []}
        planned={planned}
        spans={timeOff.data ?? []}
        actions={actions}
        onOpenWork={onSelect}
        waiting={waiting}
        onFill={(workId, date) => land(carryWork(workId), date)}
        onPast={(id, date, out) =>
          place(
            id,
            date,
            // It stands on the day first, and the day and the link it went out
            // under are asked for next.
            out ? (releaseId) => setDialog({ kind: 'release', releaseId, day: date }) : undefined,
          )
        }
      />
      {planningPeriod && <PlanPeriodDialog open onOpenChange={setPlanningPeriod} />}
      {checkingMonth && (
        <QuotaReportDialog
          open
          onOpenChange={setCheckingMonth}
          subject={{ month: anchor.slice(0, 7) }}
          title={t('quota.titleMonth', { month: formatYearMonth(anchor.slice(0, 7)) })}
        />
      )}
    </Frame>
  )
}
