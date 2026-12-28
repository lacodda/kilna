import i18n from '@/i18n'

/*
 * Numbers, dates and durations, said in the interface's language.
 *
 * One place, because until v0.77 there were thirty: a score was `toFixed(1)`,
 * so a Russian window read "7.5" where it writes "7,5"; a date in a table was
 * the first ten characters of a timestamp, "2026-09-15", while the journal
 * beside it said "Sep 15"; a run took "1m 05s" in every language. Everything
 * here asks `Intl` in the language the window is in - not the machine's - so
 * a Russian interface on an English machine reads as Russian throughout.
 *
 * Each takes the language as an optional last argument for the tests; the
 * window never passes it.
 */

const current = () => i18n.resolvedLanguage ?? 'en'

/** Formatters are not cheap to build and are asked for per cell; kept per shape. */
const cache = new Map<string, Intl.NumberFormat | Intl.DateTimeFormat>()

function numbers(language: string, options: Intl.NumberFormatOptions): Intl.NumberFormat {
  const key = `n|${language}|${JSON.stringify(options)}`
  let found = cache.get(key) as Intl.NumberFormat | undefined
  if (found === undefined) {
    found = new Intl.NumberFormat(language, options)
    cache.set(key, found)
  }
  return found
}

function dates(language: string, options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const key = `d|${language}|${JSON.stringify(options)}`
  let found = cache.get(key) as Intl.DateTimeFormat | undefined
  if (found === undefined) {
    found = new Intl.DateTimeFormat(language, options)
    cache.set(key, found)
  }
  return found
}

/**
 * A number with a fixed count of decimals: a score's `7.5`, a total's `68`.
 * The count is always shown, so a column of scores lines up.
 */
export function formatNumber(value: number, decimals = 1, language = current()): string {
  return numbers(language, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(value)
}

/** A change as a share of what was before: `+12%`. */
export function formatShare(change: number, language = current()): string {
  return numbers(language, {
    style: 'percent',
    signDisplay: 'exceptZero',
    maximumFractionDigits: 0,
  }).format(change)
}

/** A change, signed: `+2.5`, `-1.0`; nothing is said about no change but `0.0`. */
export function formatDelta(value: number, decimals = 1, language = current()): string {
  return numbers(language, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
    signDisplay: 'exceptZero',
  }).format(value)
}

/**
 * How many decimals a score's total is said with. One, and one everywhere:
 * the Score tab said a total four ways - a row `67.5`, the trend `68`, the
 * header its own rounding - so the same score read as two numbers on one
 * screen. Whole numbers would be shorter, but a total of 77.5 said as `78`
 * beside a tier that starts at 78 and was not reached is a contradiction the
 * reader cannot resolve; one decimal is the precision the journal records.
 */
const TOTAL_DECIMALS = 1

/** A score's total: `67.5`, `78.0`. */
export function formatTotal(value: number, language = current()): string {
  return formatNumber(value, TOTAL_DECIMALS, language)
}

/**
 * What one total did to the one before it: `+2.5`, `-1.0` - and `null` when
 * the change is too small to show at the precision a total is said with, so
 * a row never reads `+0.0` beside two totals that look the same.
 */
export function formatTotalDelta(value: number, language = current()): string | null {
  if (Math.round(Math.abs(value) * 10 ** TOTAL_DECIMALS) === 0) return null
  return formatDelta(value, TOTAL_DECIMALS, language)
}

/** What a run cost, in the dollars the CLI reports it in. */
export function formatCost(usd: number, decimals = 2, language = current()): string {
  return numbers(language, {
    style: 'currency',
    currency: 'USD',
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(usd)
}

/**
 * The day part of a date or a timestamp, as a string of `YYYY-MM-DD`: a
 * timestamp's own calendar day where it was written, not the UTC one.
 */
function dayOf(value: string): Date {
  // A bare date is a day, not a moment: read at noon so no time zone moves it.
  return /^\d{4}-\d{2}-\d{2}$/.test(value) ? new Date(`${value}T12:00:00`) : new Date(value)
}

/**
 * A size on disk: "640 kB", "12.4 MB", "1.2 ГБ" - in the unit a person
 * would say it in, to one decimal past the kilobyte.
 */
export function formatBytes(bytes: number, language = current()): string {
  const [unit, size]: [string, number] =
    bytes < 1024
      ? ['byte', bytes]
      : bytes < 1024 ** 2
        ? ['kilobyte', bytes / 1024]
        : bytes < 1024 ** 3
          ? ['megabyte', bytes / 1024 ** 2]
          : ['gigabyte', bytes / 1024 ** 3]
  return numbers(language, {
    style: 'unit',
    unit,
    unitDisplay: 'short',
    maximumFractionDigits: unit === 'byte' || unit === 'kilobyte' ? 0 : 1,
  }).format(size)
}

/**
 * A day: "Sep 15", "15 сент." - with the year only when it is not this one,
 * where it would be the one thing worth saying.
 */
export function formatDay(value: string, language = current(), now = new Date()): string {
  const day = dayOf(value)
  // Said as it came rather than thrown: a malformed date on one row must not
  // take the screen down with it.
  if (Number.isNaN(day.getTime())) return value
  const thisYear = day.getFullYear() === now.getFullYear()
  return dates(language, {
    day: 'numeric',
    month: 'short',
    ...(thisYear ? {} : { year: 'numeric' }),
  }).format(day)
}

/** A day with its month whole: "January 14", "14 января" - where it stands in a
 *  sentence. The year, as in {@link formatDay}, only when it is another. */
export function formatDayWhole(value: string, language = current(), now = new Date()): string {
  const day = dayOf(value)
  if (Number.isNaN(day.getTime())) return value
  const thisYear = day.getFullYear() === now.getFullYear()
  return dates(language, {
    day: 'numeric',
    month: 'long',
    ...(thisYear ? {} : { year: 'numeric' }),
  }).format(day)
}

/**
 * A day with its weekday: "Mon, Oct 5", "пн, 5 окт." - how a list of days
 * names each one, where the weekday is half of what is being read.
 */
export function formatWeekday(value: string, language = current(), now = new Date()): string {
  const day = dayOf(value)
  if (Number.isNaN(day.getTime())) return value
  const thisYear = day.getFullYear() === now.getFullYear()
  return dates(language, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    ...(thisYear ? {} : { year: 'numeric' }),
  }).format(day)
}

/**
 * A day of a month named above it: "Tue 5", "вт, 5" - the weekday and the
 * number, where the month and the year are already the heading's.
 */
export function formatDayOfMonth(value: string, language = current()): string {
  const day = dayOf(value)
  if (Number.isNaN(day.getTime())) return value
  return dates(language, { weekday: 'short', day: 'numeric' }).format(day)
}

/** A month and its year, as a calendar names the month it shows. */
export function formatMonth(year: number, month: number, language = current()): string {
  return dates(language, { month: 'long', year: 'numeric' }).format(new Date(year, month - 1, 1))
}

/** A month's name alone and whole - "February", "февраль" - where the year is
 *  said beside it. */
export function formatMonthWord(month: number, language = current()): string {
  return dates(language, { month: 'long' }).format(new Date(2001, month - 1, 1))
}

/** A month's name alone and short - "Mar", "март" - under a year said above. */
export function formatMonthName(month: number, language = current()): string {
  return dates(language, { month: 'short' }).format(new Date(2001, month - 1, 1))
}

/** A day of any year, kept as `MM-DD`: "Dec 1", "1 дек."; anything else as it
 *  came. */
export function formatDayOfYear(value: string, language = current()): string {
  const [, month, day] = /^(\d{2})-(\d{2})$/.exec(value) ?? []
  // A leap year, so the 29th of February is a day of it.
  return month === undefined || day === undefined
    ? value
    : dates(language, { day: 'numeric', month: 'short' }).format(
        new Date(2024, Number(month) - 1, Number(day)),
      )
}

/** A month as it is written down, `YYYY-MM`, said the same way; anything
 *  else as it came. */
export function formatYearMonth(value: string, language = current()): string {
  const [, year, month] = /^(\d{4})-(0[1-9]|1[0-2])$/.exec(value) ?? []
  return year === undefined || month === undefined
    ? value
    : formatMonth(Number(year), Number(month), language)
}

/**
 * When something happened, as a feed says it: the time for today, the day
 * for anything before.
 */
export function formatMoment(timestamp: string, language = current(), now = new Date()): string {
  const at = new Date(timestamp)
  if (Number.isNaN(at.getTime())) return timestamp
  const today = at.toDateString() === now.toDateString()
  return today
    ? dates(language, { hour: '2-digit', minute: '2-digit' }).format(at)
    : formatDay(timestamp, language, now)
}

/** A day as a date field takes it typed, in the window's language (v0.159):
 *  `1 дек. 2026 г.`, `Dec 1, 2026` - what YouTube Studio's date box reads.
 *  The day is a calendar day: no zone moves it. */
export function formatTypedDate(day: string, language = current()): string {
  const at = new Date(`${day.slice(0, 10)}T00:00:00Z`)
  if (Number.isNaN(at.getTime())) return day
  return dates(language, {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(at)
}

/** The time of day of a timestamp, where the window is: "14:12". For a line
 *  under a heading that already says the day. */
export function formatTime(timestamp: string, language = current()): string {
  const at = new Date(timestamp)
  if (Number.isNaN(at.getTime())) return timestamp
  return dates(language, { hour: '2-digit', minute: '2-digit' }).format(at)
}

/** "today" and "yesterday" in each language, which `Intl` already knows. */
const relatives = new Map<string, Intl.RelativeTimeFormat>()

function relative(language: string): Intl.RelativeTimeFormat {
  let found = relatives.get(language)
  if (found === undefined) {
    found = new Intl.RelativeTimeFormat(language, { numeric: 'auto' })
    relatives.set(language, found)
  }
  return found
}

/**
 * When something happened, as a record says it: the day and the time, always
 * both - "today · 14:12", "yesterday · 20:41", "Sep 14 · 10:22".
 *
 * A feed can drop the time of an older line; a record cannot. The history and
 * the trash said only "Sep 14" for anything before today, so two deletions an
 * hour apart read as the same moment, and which of them to restore was a
 * guess. The two nearest days are named because they are the ones a person
 * counts back to without a calendar.
 */
export function formatStamp(timestamp: string, language = current(), now = new Date()): string {
  const at = new Date(timestamp)
  if (Number.isNaN(at.getTime())) return timestamp
  const time = dates(language, { hour: '2-digit', minute: '2-digit' }).format(at)
  // Calendar days where the window is, not 24-hour spans: a line written at
  // 23:50 is "yesterday" ten minutes after midnight. Rounded, because a day
  // that crosses a clock change is 23 or 25 hours long.
  const midnight = (moment: Date) =>
    new Date(moment.getFullYear(), moment.getMonth(), moment.getDate()).getTime()
  const daysAgo = Math.round((midnight(now) - midnight(at)) / 86_400_000)
  const day =
    daysAgo === 0 || daysAgo === 1
      ? relative(language).format(-daysAgo, 'day')
      : formatDay(timestamp, language, now)
  return `${day} · ${time}`
}

/**
 * How long something took: `4s`, `1m 12s`, `2h 05m` in English, each
 * language's own narrow units elsewhere. Rounded to the second, because a run
 * is answered by a model over a network and the milliseconds are noise; under
 * a second it says `<1s` rather than `0s`, which would read as "instant" for
 * something that did happen. Null for a length nobody measured.
 */
export function formatDuration(ms: number | null, language = current()): string | null {
  if (ms === null || !Number.isFinite(ms) || ms < 0) return null
  const unit = (value: number, name: string, pad = false) =>
    numbers(language, {
      style: 'unit',
      unit: name,
      unitDisplay: 'narrow',
      minimumIntegerDigits: pad ? 2 : 1,
    }).format(value)

  const seconds = Math.round(ms / 1000)
  if (seconds < 1) return `<${unit(1, 'second')}`
  if (seconds < 60) return unit(seconds, 'second')
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${unit(minutes, 'minute')} ${unit(seconds % 60, 'second', true)}`
  return `${unit(Math.floor(minutes / 60), 'hour')} ${unit(minutes % 60, 'minute', true)}`
}

/**
 * A length of time as an estimate says it (v0.178): rounded to what can be
 * known of it - five seconds under a minute, whole minutes under an hour,
 * five minutes past it. `formatDuration` says a measured time to the second;
 * an estimate that precise would claim a knowledge nobody has.
 */
export function formatAbout(ms: number, language = current()): string | null {
  if (!Number.isFinite(ms) || ms < 0) return null
  const unit = (value: number, name: string) =>
    numbers(language, { style: 'unit', unit: name, unitDisplay: 'narrow' }).format(value)
  const seconds = ms / 1000
  if (seconds < 55) return unit(Math.max(5, Math.round(seconds / 5) * 5), 'second')
  const minutes = Math.max(1, Math.round(seconds / 60))
  if (minutes < 60) return unit(minutes, 'minute')
  const rounded = Math.round(minutes / 5) * 5
  const rest = rounded % 60
  return rest === 0
    ? unit(rounded / 60, 'hour')
    : `${unit(Math.floor(rounded / 60), 'hour')} ${unit(rest, 'minute')}`
}

/** Several things named in a row: `a, b and c`. */
export function formatList(words: readonly string[], language = current()): string {
  return new Intl.ListFormat(language, { type: 'conjunction' }).format(words)
}
