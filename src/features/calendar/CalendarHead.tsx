import {
  CalendarArrowDown,
  CalendarClock,
  CalendarOff,
  CalendarPlus,
  CalendarRange,
  Eye,
  FileInput,
  Link2,
  ListChecks,
  MessageSquare,
  Pin,
  PinOff,
  Send,
  Table,
  Upload,
} from 'lucide-react'
import { Chip } from '@/components/ui/chip'
import { useTranslation } from 'react-i18next'
import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  FilePenLine,
  MoreHorizontal,
} from 'lucide-react'
import type { ScheduledRelease } from '@/lib/api/types'
import type { KindFilter } from '@/lib/calendarFilter'
import { otherLayout, type CalendarLayout } from '@/lib/calendarLayout'
import { periodOf, stepAnchor, VIEWS, type CalendarView } from '@/lib/calendarPeriod'
import { formatDay, formatMonth } from '@/lib/format'
import { monthOf, today } from '@/lib/month'
import type { Publisher } from '@/lib/publishers'
import { MonthPicker } from '@/components/MonthPicker'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuSeparator, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { KindFilterBar } from '@/features/calendar/KindFilterBar'
import { QueueDrop } from '@/features/calendar/QueueDrop'
import type { DropTarget } from '@/features/calendar/useCalendarDrag'

interface Props {
  view: CalendarView
  onViewChange: (view: CalendarView) => void
  /** The day the screen is on: the views show its month or its week. */
  anchor: string
  onAnchorChange: (anchor: string) => void
  onToday: () => void
  /** Whether today is among the days on screen. */
  todayShown: boolean
  /** Everything with a date, unfiltered: the chips count the whole calendar. */
  slots: readonly ScheduledRelease[]
  kind: KindFilter
  onKindChange: (kind: KindFilter) => void
  /** How many planned slots there are, and whether they are drawn (v0.138). */
  plans: number
  showPlans: boolean
  onShowPlans: (show: boolean) => void
  /** How many planned releases of the period the fields batch would write. */
  planned: number
  onFillFields: () => void
  fillingFields: boolean
  /** The days the calendar is closed, and what closing them asks. */
  onTimeOff: () => void
  /** Shift the plan from a day on. */
  onShift: () => void
  /** Keep, or free, every planned date of the period on screen. */
  onPinPeriod: (pinned: boolean) => void
  pinning: boolean
  /** The month on screen as a Markdown table, every dated release as an
      iCalendar file, and a plan read from a CSV file (v0.104). */
  onExportMonth: () => void
  onExportIcs: () => void
  onImportPlan: () => void
  /** The month on screen checked against the space's rules (v0.151). */
  onCheckQuotas: () => void
  /** A month, a quarter or a year laid out ahead (v0.152). */
  onPlanPeriod: () => void
  /** Put out by hand what the coming days hold (v0.180). */
  onPutOut: () => void
  /** The plugins the profile's doors go out through (v0.226): the period
   *  put out through each, the releases each finds on its platform, and
   *  their pinned comments put up there (v0.229). */
  publishers: readonly Publisher[]
  onPutOutThrough: (publisher: Publisher) => void
  onFindLinks: (publisher: Publisher) => void
  onPins: (publisher: Publisher) => void
  /** Who can still see what went out, read on the platform (v0.249). */
  onAvailability: (publisher: Publisher) => void
  width: CalendarLayout
  onWidthChange: (width: CalendarLayout) => void
  /** Where a carried release goes back to the queue while the queue is hidden:
   * the full-width month has nowhere else to put it. Absent otherwise. */
  drop?: { over: boolean; target: DropTarget }
}

/**
 * The screen's head, in one row: the period and its arrows, the way back to
 * today, how the plan is looked at, the kinds it shows, and what acts on the
 * period as a whole.
 *
 * Three rows stood here until v0.79 - the title and arrows over the grid, the
 * chips and the actions above them, the plan's banner above those - and the
 * month's name was the smallest text on the screen. The mockup's head is one
 * row with the title at its size. The row is a container: below a width that
 * holds everything, the fields action folds to its glyph (the words stay its
 * name and its tooltip), and only a window narrower still wraps the row -
 * never squeezing the title into two words.
 *
 * What acts on the calendar rather than on a release - the closed days, a
 * shift, keeping a period's dates (v0.96) - is one menu at the end: done now
 * and then, and a row of buttons for each would push the kinds off the head.
 */
export function CalendarHead({
  view,
  onViewChange,
  anchor,
  onAnchorChange,
  onToday,
  todayShown,
  slots,
  kind,
  onKindChange,
  plans,
  showPlans,
  onShowPlans,
  planned,
  onFillFields,
  fillingFields,
  onTimeOff,
  onShift,
  onPinPeriod,
  pinning,
  onExportMonth,
  onExportIcs,
  onImportPlan,
  onCheckQuotas,
  onPlanPeriod,
  onPutOut,
  publishers,
  onPutOutThrough,
  onFindLinks,
  onPins,
  onAvailability,
  width,
  onWidthChange,
  drop,
}: Props) {
  const { t } = useTranslation()
  const now = today()
  const period = periodOf(view, anchor)
  const widen = width === 'queue' ? 'calendar.widen' : 'calendar.showQueue'
  const week = view === 'week'
  const { year, month } = monthOf(anchor)
  const title = week
    ? `${formatDay(period.from)} – ${formatDay(period.to)}`
    : formatMonth(year, month)
  // What each month holds, for the picker to say: a month is looked for by
  // what went out in it as often as by its name.
  const counts = new Map<string, number>()
  for (const slot of slots) {
    const held = slot.scheduled_at?.slice(0, 7)
    if (held !== undefined) counts.set(held, (counts.get(held) ?? 0) + 1)
  }
  const previous = week ? 'calendar.previousWeek' : 'calendar.previousMonth'
  const next = week ? 'calendar.nextWeek' : 'calendar.nextMonth'

  return (
    <div className="@container flex w-full flex-wrap items-center gap-2">
      <Button
        variant="icon"
        size="icon-sm"
        aria-label={t(previous)}
        title={t(previous)}
        onClick={() => onAnchorChange(stepAnchor(view, anchor, -1))}
      >
        <ChevronLeft aria-hidden />
      </Button>
      {/* A fixed width, so the arrows do not move under the pointer as the
          months' names change length. The first letter up, not every word's:
          "Октябрь 2026 г.", never "Октябрь 2026 Г." or "5 Окт. – 11 Окт.".
          Pressed, it opens any month of any year (v0.236): the arrows are for
          the one beside. */}
      <h1>
        <MonthPicker
          value={anchor}
          counts={counts}
          // The month today is in is gone to at today, as its button does; any
          // other at its first day.
          onPick={(picked) => onAnchorChange(now.startsWith(picked) ? now : `${picked}-01`)}
          trigger={
            <Button
              variant="icon"
              title={t('calendar.pickMonth')}
              className="min-w-40 gap-1 px-2 text-lg text-text font-semibold"
            >
              <span className="first-letter:uppercase">{title}</span>
              <ChevronDown aria-hidden className="size-4 shrink-0 text-faint" />
            </Button>
          }
        />
      </h1>
      <Button
        variant="icon"
        size="icon-sm"
        aria-label={t(next)}
        title={t(next)}
        onClick={() => onAnchorChange(stepAnchor(view, anchor, 1))}
      >
        <ChevronRight aria-hidden />
      </Button>

      {/* Always there, and out of use on the period holding today: a button
          that came and went moved everything after it along the row. The
          agenda is longer than the window, so there it leads to today from
          anywhere in the month. */}
      <Button
        size="sm"
        disabled={view !== 'agenda' && todayShown}
        onClick={onToday}
        title={t('calendar.todayHint')}
      >
        {t('calendar.today')}
      </Button>

      <SegmentedControl
        aria-label={t('calendar.view.label')}
        value={view}
        onValueChange={(nextView) => onViewChange(nextView as CalendarView)}
      >
        {VIEWS.map((one) => (
          <Segment key={one} value={one}>
            {t(`calendar.view.${one}`)}
          </Segment>
        ))}
      </SegmentedControl>

      <KindFilterBar slots={slots} value={kind} onChange={onKindChange} />
      {plans > 0 && (
        <Chip pressed={showPlans} onPressedChange={onShowPlans} count={plans}>
          <CalendarClock aria-hidden className="size-3.5 shrink-0" />
          {t('workPlan.filter')}
        </Chip>
      )}

      <div className="ml-auto flex items-center gap-2">
        {drop !== undefined ? (
          <QueueDrop active over={drop.over} target={drop.target} className="w-auto" />
        ) : (
          <>
            {/* Everything still planned in the period, written in one pass.
                It reads what the period holds rather than what the chips are
                showing: a narrowed view is a way of looking, not an
                instruction about which releases to write. */}
            {planned > 0 && (
              <Button
                size="sm"
                aria-label={t('calendar.fields.action')}
                title={t('calendar.fields.action')}
                disabled={fillingFields}
                onClick={onFillFields}
              >
                <FilePenLine aria-hidden />
                <span className="hidden @min-[68rem]:inline">{t('calendar.fields.action')}</span>
              </Button>
            )}

            <Menu>
              <MenuTrigger
                render={
                  <Button
                    variant="icon"
                    size="icon-sm"
                    aria-label={t('calendar.more')}
                    title={t('calendar.more')}
                  />
                }
              >
                <MoreHorizontal aria-hidden />
              </MenuTrigger>
              <MenuPopup align="end">
                <MenuAction icon={Send} onClick={onPutOut}>
                  {t('studio.coming')}
                </MenuAction>
                {publishers.map((publisher) => (
                  <MenuAction
                    icon={Upload}
                    key={`queue-${publisher.executable}`}
                    onClick={() => onPutOutThrough(publisher)}
                  >
                    {t(week ? 'publish.queue.menuWeek' : 'publish.queue.menuMonth', {
                      service: publisher.service,
                    })}
                  </MenuAction>
                ))}
                {publishers
                  .filter((publisher) => publisher.offers.includes('links'))
                  .map((publisher) => (
                    <MenuAction
                      icon={Link2}
                      key={`links-${publisher.executable}`}
                      onClick={() => onFindLinks(publisher)}
                    >
                      {t('publish.links.menu', { service: publisher.service })}
                    </MenuAction>
                  ))}
                {publishers
                  .filter((publisher) => publisher.offers.includes('availability'))
                  .map((publisher) => (
                    <MenuAction
                      icon={Eye}
                      key={`availability-${publisher.executable}`}
                      onClick={() => onAvailability(publisher)}
                    >
                      {t('availability.check.menu', { service: publisher.service })}
                    </MenuAction>
                  ))}
                {publishers
                  .filter((publisher) => publisher.offers.includes('pins'))
                  .map((publisher) => (
                    <MenuAction
                      icon={MessageSquare}
                      key={`pins-${publisher.executable}`}
                      onClick={() => onPins(publisher)}
                    >
                      {t('publish.pins.menu', { service: publisher.service })}
                    </MenuAction>
                  ))}
                <MenuSeparator />
                <MenuAction icon={CalendarOff} onClick={onTimeOff}>
                  {t('timeOff.menu')}
                </MenuAction>
                <MenuAction icon={CalendarArrowDown} onClick={onShift}>
                  {t('shift.menu')}
                </MenuAction>
                <MenuAction icon={ListChecks} onClick={onCheckQuotas}>
                  {t('quota.checkMonth')}
                </MenuAction>
                <MenuAction icon={CalendarRange} onClick={onPlanPeriod}>
                  {t('period.menu')}
                </MenuAction>
                <MenuSeparator />
                <MenuAction icon={Pin} disabled={pinning} onClick={() => onPinPeriod(true)}>
                  {t(week ? 'calendar.pinWeek' : 'calendar.pinMonth')}
                </MenuAction>
                <MenuAction icon={PinOff} disabled={pinning} onClick={() => onPinPeriod(false)}>
                  {t(week ? 'calendar.unpinWeek' : 'calendar.unpinMonth')}
                </MenuAction>
                <MenuSeparator />
                <MenuAction icon={Table} onClick={onExportMonth}>
                  {t('calendar.files.exportMonth')}
                </MenuAction>
                <MenuAction icon={CalendarPlus} onClick={onExportIcs}>
                  {t('calendar.files.exportIcs')}
                </MenuAction>
                <MenuAction icon={FileInput} onClick={onImportPlan}>
                  {t('calendar.files.importPlan')}
                </MenuAction>
              </MenuPopup>
            </Menu>

            {/* At the far end: it is about how much of the screen the month
                gets, and is not an action on a release. */}
            <Button
              variant="icon"
              size="icon-sm"
              aria-label={t(widen)}
              title={t(widen)}
              onClick={() => onWidthChange(otherLayout(width))}
            >
              {width === 'queue' ? <ChevronsRight aria-hidden /> : <ChevronsLeft aria-hidden />}
            </Button>
          </>
        )}
      </div>
    </div>
  )
}
