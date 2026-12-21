import { CalendarClock } from 'lucide-react'
import type { PlanShown } from '@/features/calendar/WorkPlanEditor'
import { useTranslation } from 'react-i18next'
import { Lock } from 'lucide-react'
import { CLOSED_LOOK, closingOf, sayClosing } from '@/lib/availability'
import type { ScheduledRelease } from '@/lib/api/types'
import type { Ghost } from '@/lib/layout'
import { accentFor, coverStyle } from '@/lib/cover'
import { useCovers } from '@/lib/useCovers'
import { KindGlyph } from '@/lib/releaseIcon'
import { daysBetween, missing, sayNeed } from '@/lib/readiness'
import { openExternal, shortLink } from '@/lib/link'
import { allOf, labelOf, sayRelease, useProfile } from '@/lib/useProfile'
import { StageDial } from '@/components/StageDial'
import { stageAt } from '@/lib/stages'
import { axesOf, resolveVibe, vibeWords } from '@/lib/vibe'
import { VibeIcon } from '@/components/VibeIcon'
import { WorkVibeMark } from '@/components/WorkVibeMark'
import { BigCalendarItem } from '@/components/ui/big-calendar-item'
import { Button } from '@/components/ui/button'
import { PreviewCard, PreviewCardPopup, PreviewCardTrigger } from '@/components/ui/preview-card'
import { RepeatMark } from '@/components/RepeatMark'
import { ReadyMark } from '@/features/calendar/ReadyMark'
import { DayCard } from '@/features/calendar/DayCard'
import type { SplitTitle } from '@/lib/splitTitles'
import { cn } from '@/lib/utils'
import { formatNumber } from '@/lib/format'
import { markLabel, useRepeatMark } from '@/lib/repeats'
import { zoneLabel } from '@/lib/zonedTime'

interface Props {
  slot: ScheduledRelease
  /** The day the line sits on, for how urgent its gaps are. */
  date: string
  /** Today, so urgency is measured from one clock rather than each line's own. */
  now: string
  dragging: boolean
  /** A press landed on the line; the hook decides whether it becomes a drag. */
  onGrab: (event: React.PointerEvent) => void
  onOpen: () => void
  /** Drawn as the thing under the pointer rather than as a line on a day. */
  carried?: boolean
  /** The title in two parts, where another of the view begins like it: the
   *  start gives way to a narrow day, the end that tells it apart stays. */
  split?: SplitTitle
  /** How tall it is drawn; a line of the month's grid unless said. */
  tall?: Tall
  /** Drawn as the week draws it: its cover, its hour, its name whole. */
  card?: boolean
}

/** How tall a chip stands: the grid's own line, a row of the agenda - a list
 *  that scrolls does not count its lines - and the two heights of a day with
 *  room to spare: two lines of words, or a picture to look at. */
export type Tall = 'line' | 'row' | 'roomy' | 'big'

const HEIGHT: Record<Tall, string | undefined> = {
  line: undefined,
  row: 'h-9',
  roomy: 'h-11',
  // The marks one under another, so the width is the title's.
  big: cn(
    'h-17 [&>[data-chip]>:last-child]:flex-col [&>[data-chip]>:last-child]:gap-1',
    // On a narrow one they are at most a dot, and the gap before it is a letter.
    '@max-[8rem]:[&>[data-chip]>:last-child]:-ml-1',
  ),
}

/** The same heights on the month, in pixels. */
const PIXELS = { line: 24, roomy: 44, big: 68 } as const

/**
 * The tallest a day's chips may stand with all of them in its room: `held` of
 * them in `room` pixels, under the line that names the day when it is closed.
 * A day too full for any height folds its lines, which is the grid's.
 */
export function tallIn(room: number, held: number, closed: boolean): keyof typeof PIXELS {
  const left = room - (closed ? PIXELS.line : 0)
  if (held * PIXELS.big <= left) return 'big'
  return held * PIXELS.roomy <= left ? 'roomy' : 'line'
}

/* The picture's width at each of those heights: a crop while the chip is
 * narrow, and the whole of a wide picture once it is wide enough for both. */
/** The longer side, in CSS pixels, of the largest box a cover fills on the
 *  calendar: a day's card in the week view is its column wide. One size for
 *  every box, so that a cover is fetched once however it is drawn. */
const CALENDAR_COVER = 192

const COVER_WIDTH: Record<Tall, string> = {
  line: 'w-5 @min-[12rem]:w-9',
  row: 'w-8 @min-[12rem]:w-14',
  roomy: 'w-7 @min-[8rem]:w-10 @min-[14rem]:w-18',
  big: 'w-8 @min-[8rem]:w-16 @min-[16rem]:w-28',
}

/**
 * The chip with a picture at its head: flush with three of its edges, over the
 * whole of its height. The item is dowel's, and draws its own padding.
 */
const FLUSH = '[&>[data-chip]]:pl-0 [&>[data-chip]>:first-child]:self-stretch'

/**
 * A work's picture at the head of its chip (v0.246): as tall as the chip, on
 * a narrow one too. It was a square of fourteen pixels, and only where the
 * chip was a hundred and sixty wide - on a month of a small window nothing
 * told two songs apart but six letters and a tint.
 *
 * A work with no picture has its colour on the chip already, so it gets none
 * here and the title keeps the room.
 */
function ChipCover({
  workId,
  cover,
  tall,
}: {
  workId: string
  cover: string | undefined
  tall: Tall
}) {
  if (cover === undefined) return null
  return (
    <span
      aria-hidden
      data-cover
      className={cn('shrink-0 self-stretch rounded-l-sm', COVER_WIDTH[tall])}
      style={coverStyle(workId, cover)}
    />
  )
}

/**
 * A title as its chip has room for it: whole while it fits, and where it does
 * not, the part it shares with another title shortened and the part that tells
 * it apart kept (v0.237). The window measures, so nothing is cut that fits.
 */
function ChipTitle({ title, split, tall }: { title: string; split?: SplitTitle; tall: Tall }) {
  const roomy = tall === 'roomy' || tall === 'big'
  if (split === undefined || split.tail === '') {
    if (!roomy) return title
    return (
      <span
        className={cn(
          'break-words whitespace-normal hyphens-auto',
          tall === 'big' ? 'line-clamp-4' : 'line-clamp-2',
        )}
      >
        {title}
      </span>
    )
  }
  return (
    <span className={cn('flex min-w-0', roomy && 'flex-col')}>
      <span
        className={cn(
          'min-w-0',
          tall === 'big' ? 'line-clamp-3 break-words whitespace-normal hyphens-auto' : 'truncate',
        )}
      >
        {split.head}
      </span>
      <span
        className={cn(
          'truncate',
          roomy ? 'font-normal' : 'max-w-3/4 shrink-0 whitespace-pre',
          tall === 'big' && 'text-2xs',
        )}
      >
        {split.tail}
      </span>
    </span>
  )
}

/**
 * One booked release on a day, in one line: dowel's BigCalendarItem.
 *
 * The line is the work's own colour, as a soft fill with ink of the same hue
 * (decision 01.09, kept on 24.09): the same song is the same colour on every
 * day it goes out, and the kind is the glyph at the end. A release that went
 * out is `done` - a weaker fill and quieter ink, still readable, where kilna
 * drew it at 60% until v0.110 and its words measured 2.7:1.
 *
 * The picture and the title come first (v0.246). The line is a container, and
 * what stands beside them comes in by the line's own width, each where it
 * costs the title nothing (v0.195: at 1200 pixels a month's chip was 88 wide
 * and its marks left the title six letters):
 *   - under 8rem - a month on a small window - the two have the line; a gap
 *     in readiness or a repeat is a dot, and the rest is in the tooltip and
 *     the hover card;
 *   - from 8rem, the glyphs: what is missing, the pin, the kind;
 *   - from 10rem, the work's stage;
 *   - from 12rem the hour, and from 14rem the vibe - a day of the week, a row
 *     of the agenda.
 *
 * The same line everywhere a release is drawn on the calendar: the month, the
 * week, the agenda, and the copy that travels under the pointer.
 */
export function ReleaseLine({
  slot,
  date,
  now,
  dragging,
  onGrab,
  onOpen,
  carried = false,
  split,
  tall = 'line',
  card = false,
}: Props) {
  const cover = useCovers(CALENDAR_COVER).get(slot.work_id)
  const { t, i18n } = useTranslation()
  const profile = useProfile()
  const releaseKinds = allOf(profile.config, 'release_kinds')

  const kind = releaseKinds.find((entry) => entry.key === slot.kind)
  const released = slot.status === 'released'
  const closing = closingOf(slot)
  const gaps = missing(slot.readiness)
  const stage = stageAt(profile.config, slot.work_stage)
  const vibe = resolveVibe(axesOf(profile.config), slot.work_vibe?.vibe)
  // The guard's mark of the song this release is made from (ADR 0054): a
  // month is where a song is placed, so it is where a repeat is seen.
  const repeat = useRepeatMark(slot.work_id)

  // Only in the tooltip and the card: a one-line chip has no room for a word.
  const what = sayRelease(profile.config, slot)

  // The word for everyone the glyphs do not reach. The card below is a
  // shortcut for people who can see it hover; this is the fact itself.
  const label = `${slot.work_title} · ${what}`

  // The day underneath books a date; the line opens what is already booked. A
  // press that turned into a drag never reaches here: the gesture starts only
  // after the pointer has travelled.
  const openIt = (event: React.MouseEvent) => {
    event.stopPropagation()
    onOpen()
  }

  const line = card ? (
    <DayCard
      workId={slot.work_id}
      cover={cover}
      done={released}
      hint={label}
      data-release-id={slot.id}
      onPointerDown={released ? undefined : onGrab}
      onClick={openIt}
      className={cn(!released && 'cursor-grab', dragging && 'opacity-30')}
      face={
        <>
          {slot.hour !== undefined && (
            <span
              className={cn(
                'font-mono text-2xs font-normal tabular-nums',
                slot.hour.usual && 'text-dim',
              )}
            >
              {slot.hour.time}
            </span>
          )}
          <RepeatMark mark={repeat} tooltip={false} />
          <ReadyMark release={slot} daysLeft={daysBetween(now, date)} />
          {slot.slot_pinned_at !== null && <Lock aria-hidden className="size-2.5" />}
          <StageDial stage={stage} size={10} />
          <KindGlyph icon={kind?.icon} className="size-3" />
        </>
      }
    >
      {slot.work_title}
    </DayCard>
  ) : (
    <BigCalendarItem
      color={accentFor(slot.work_id)}
      done={released}
      title={label}
      // Read by the day's menu, which offers the release's form (v0.195).
      data-release-id={slot.id}
      onPointerDown={released || carried ? undefined : onGrab}
      onClick={carried ? undefined : openIt}
      className={cn(
        '@container',
        HEIGHT[tall],
        cover !== undefined && FLUSH,
        // A released release still opens; only a planned one moves.
        !carried && !released && 'cursor-grab',
        // The line left behind while its copy travels: dimmed, so the day it
        // came from still reads as spoken for.
        dragging && 'opacity-30',
        // The copy is under the pointer; it must not answer
        // `elementFromPoint` instead of the day beneath it.
        carried && 'pointer-events-none',
      )}
      start={
        <>
          <ChipCover workId={slot.work_id} cover={cover} tall={tall} />
          {/* The hour, where the line is wide enough to say it before the
              title - a week's day on a wide window, the agenda's rows. A
              usual hour (v0.182) is the rule's, not the release's word, and
              reads fainter. */}
          {slot.hour !== undefined && (
            <span
              className={cn(
                'hidden font-mono text-2xs font-normal tabular-nums @min-[12rem]:inline [[data-cover]+&]:ml-1',
                slot.hour.usual && 'text-dim',
              )}
            >
              {slot.hour.time}
            </span>
          )}
        </>
      }
      end={
        <>
          {/* First among the marks: whether it could go out at all is about
              this release; whether it repeats a song is about where it is.
              No tooltip of its own - the card below says it in words. */}
          <RepeatMark mark={repeat} tooltip={false} fold />
          <ReadyMark release={slot} daysLeft={daysBetween(now, date)} fold />
          {slot.slot_pinned_at !== null && (
            <Lock aria-hidden className="hidden size-2.5 @min-[8rem]:block" />
          )}
          <StageDial stage={stage} size={10} className="hidden @min-[10rem]:block" />
          {/* What the work feels like - its own, or its song's (FR-02). */}
          {vibe !== null && (
            <VibeIcon
              vibe={vibe}
              size={14}
              words={vibeWords(vibe, i18n.resolvedLanguage ?? 'en')}
              className="hidden @min-[14rem]:block"
            />
          )}
          <KindGlyph icon={kind?.icon} className="hidden size-3 @min-[8rem]:block" />
        </>
      }
    >
      <ChipTitle title={slot.work_title} split={split} tall={tall} />
    </BigCalendarItem>
  )

  // A line travelling under the pointer is only a picture of itself: no hover
  // card, which would open over the day it is being carried to.
  if (carried) return line

  return (
    <PreviewCard>
      <PreviewCardTrigger render={line} />

      {/* Everything here is also in the release dialog one click away. The card
          is not reachable by touch and not announced by a screen reader, so it
          may only ever be a shortcut - never the one place a fact lives. */}
      <PreviewCardPopup size="sm" className="p-3">
        <p className="text-sm font-semibold leading-tight">{slot.work_title}</p>
        <p className="mt-0.5 flex items-center gap-1.5 text-xs text-dim">
          <KindGlyph icon={kind?.icon} className="size-3.5 shrink-0" />
          {what}
        </p>

        <dl className="mt-2 flex flex-col gap-1 text-xs">
          <div className="flex justify-between gap-3">
            <dt className="text-faint">{t('calendar.previewScore')}</dt>
            <dd className="font-mono tabular-nums">
              {slot.total === null ? t('calendar.previewUnscored') : formatNumber(slot.total)}
            </dd>
          </div>
          {slot.tier !== null && (
            <div className="flex justify-between gap-3">
              <dt className="text-faint">{t('calendar.previewTier')}</dt>
              <dd>{labelOf(allOf(profile.config, 'tiers'), slot.tier)}</dd>
            </div>
          )}
          {/* The hour and whose clock it is on: the line's face has the hour
              only where it is wide. */}
          {slot.hour !== undefined && (
            <div className="flex justify-between gap-3">
              <dt className="text-faint">{t('calendar.slotTime')}</dt>
              <dd className="text-right">
                <span className="font-mono tabular-nums">{slot.hour.time}</span>
                {slot.hour.usual && <span className="text-dim"> · {t('calendar.usualMark')}</span>}
                {slot.hour.time_zone !== null && (
                  <span className="text-dim"> · {zoneLabel(slot.hour.time_zone)}</span>
                )}
              </dd>
            </div>
          )}
          {/* The stage, which a narrow line leaves off its face. */}
          <div className="flex justify-between gap-3">
            <dt className="text-faint">{t('stage.label')}</dt>
            <dd className="flex items-center gap-1.5">
              <StageDial stage={stage} size={12} />
            </dd>
          </div>
          {repeat !== undefined && (
            <div className="flex justify-between gap-3">
              <dt className="text-faint">{t('repeats.caption')}</dt>
              <dd className={cn('text-right', repeat.level === 'red' ? 'text-bad' : 'text-warn')}>
                {markLabel(repeat)}
              </dd>
            </div>
          )}
          <div className="flex justify-between gap-3">
            <dt className="text-faint">{t('calendar.previewState')}</dt>
            <dd
              className={cn(
                'text-right',
                closing !== null
                  ? CLOSED_LOOK[closing.state].ink
                  : released || gaps.length === 0
                    ? 'text-good'
                    : 'text-warn',
              )}
            >
              {closing !== null
                ? sayClosing(closing, t)
                : released
                  ? t('calendar.released')
                  : gaps.length === 0
                    ? t('calendar.ready')
                    : t('calendar.notReadyHint', {
                        list: gaps.map((gap) => sayNeed(gap, profile.config, slot, t)).join(', '),
                      })}
            </dd>
          </div>
        </dl>

        {/* The link is the one thing here worth reaching for from the card
            itself. It goes through the opener rather than an anchor: inside a
            WebView `target="_blank"` reaches no browser at all. */}
        {slot.url !== null && slot.url !== '' && (
          <Button
            variant="link"
            onClick={() => void openExternal(slot.url ?? '')}
            title={slot.url}
            className="mt-2 max-w-full text-xs"
          >
            <span className="truncate">{shortLink(slot.url)}</span>
          </Button>
        )}
      </PreviewCardPopup>
    </PreviewCard>
  )
}

/**
 * A work's planned slot on its day (v0.138, FR-11): dashed like a plan, since
 * it is no booking, marked as a plan, and warmer once it is time to make it -
 * within the profile's lead days, or past its day. Pressing it opens the slot.
 *
 * It is carried to another day as a release is (v0.237): beside a chip that
 * moves, one that would not had to be opened and its date typed.
 */
export function WorkPlanLine({
  shown,
  due,
  split,
  tall,
  card,
  dragging,
  onGrab,
  onOpen,
}: {
  shown: PlanShown
  due: boolean
  split?: SplitTitle
  tall: Tall
  card: boolean
  dragging: boolean
  onGrab: (event: React.PointerEvent) => void
  onOpen: () => void
}) {
  const { t } = useTranslation()
  const cover = useCovers(CALENDAR_COVER).get(shown.plan.work_id)
  const profile = useProfile()
  const held = cn('cursor-grab', dragging && 'opacity-30')
  const marker = (
    <CalendarClock
      aria-label={due ? t('workPlan.due') : t('workPlan.marker')}
      className={cn('size-3', due ? 'text-warn' : 'text-faint')}
    />
  )
  if (card) {
    return (
      <DayCard
        tentative
        workId={shown.plan.work_id}
        cover={cover}
        hint={t('workPlan.line', { title: shown.title })}
        data-plan-id={shown.plan.id}
        onPointerDown={onGrab}
        onClick={onOpen}
        className={held}
        face={
          <>
            {marker}
            <StageDial stage={stageAt(profile.config, shown.stage)} size={10} />
            <WorkVibeMark shown={shown.vibe} size={14} />
          </>
        }
      >
        {shown.title}
      </DayCard>
    )
  }
  return (
    <BigCalendarItem
      tentative
      color={accentFor(shown.plan.work_id)}
      title={t('workPlan.line', { title: shown.title })}
      data-plan-id={shown.plan.id}
      onPointerDown={onGrab}
      onClick={onOpen}
      className={cn('@container', HEIGHT[tall], cover !== undefined && FLUSH, held)}
      start={
        cover === undefined ? undefined : (
          <ChipCover workId={shown.plan.work_id} cover={cover} tall={tall} />
        )
      }
      end={
        <>
          {/* How far along the work is and what it feels like (v0.169), as
              a booked line says them: a slot is a promise about a work, and
              these two are what is known of it before anything is booked. */}
          <StageDial
            stage={stageAt(profile.config, shown.stage)}
            size={10}
            className="hidden @min-[10rem]:block"
          />
          <WorkVibeMark shown={shown.vibe} size={14} className="hidden @min-[14rem]:block" />
          {marker}
        </>
      }
    >
      <ChipTitle title={shown.title} split={split} tall={tall} />
    </BigCalendarItem>
  )
}

/**
 * Where the auto-layout, a shift or an imported plan would put a release: the
 * booked line, `tentative` - dashed, in the work's own colour as an outline -
 * so a plan is visibly not a booking.
 *
 * Inert on purpose: the plan is approved or cancelled from the bar above the
 * month, not edited line by line.
 */
export function PlannedLine({
  ghost,
  tall = 'line',
  card = false,
}: {
  ghost: Ghost
  tall?: Tall
  card?: boolean
}) {
  const profile = useProfile()
  const cover = useCovers(CALENDAR_COVER).get(ghost.workId)
  const releaseKinds = allOf(profile.config, 'release_kinds')
  const kind = releaseKinds.find((entry) => entry.key === ghost.kind)

  if (card) {
    return (
      <DayCard
        tentative
        workId={ghost.workId}
        cover={cover}
        hint={`${ghost.title} · ${labelOf(releaseKinds, ghost.kind)}`}
        face={<KindGlyph icon={kind?.icon} className="size-3 text-faint" />}
      >
        {ghost.title}
      </DayCard>
    )
  }
  return (
    <BigCalendarItem
      tentative
      color={accentFor(ghost.workId)}
      title={`${ghost.title} · ${labelOf(releaseKinds, ghost.kind)}`}
      className={cn('@container', HEIGHT[tall], cover !== undefined && FLUSH)}
      start={
        cover === undefined ? undefined : (
          <ChipCover workId={ghost.workId} cover={cover} tall={tall} />
        )
      }
      end={<KindGlyph icon={kind?.icon} className="hidden size-3 text-faint @min-[8rem]:block" />}
    >
      <ChipTitle title={ghost.title} tall={tall} />
    </BigCalendarItem>
  )
}
