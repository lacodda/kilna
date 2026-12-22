import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import type { JournalEntry, Need, ProfileConfig } from '@/lib/api/types'
import { Chip, type ChipProps } from '@/components/ui/chip'
import { ListRow } from '@/components/ui/list-row'
import { cn } from '@/lib/utils'
import { formatStamp } from '@/lib/format'
import { journalLook, needsALook, type JournalTone } from '@/lib/journalLook'
import { isQuiet, sayNeed, type NeedOwner } from '@/lib/readiness'
import { useProfile } from '@/lib/useProfile'
import { wordedParams } from '@/lib/keysInWords'
import type { Tab } from '@/features/work/tabs'

/** A `{{name}}` i18next left standing because the entry carried no such value,
 *  together with the quotes around it. */
const UNFILLED = /\s*[«"'“]?\{\{\s*[\w.]+\s*\}\}[»"'”]?\s*/g

/**
 * The sentence for an entry, built now rather than stored.
 *
 * An entry holds a key and its values, so a line written while the interface was
 * English reads in Russian the moment the language changes. A key with no
 * translation prints as itself instead of vanishing: a line of history nobody
 * worded is still a line of history.
 *
 * A value the entry does not carry is cut out rather than shown. i18next leaves
 * an unmatched `{{title}}` exactly as written, and the owner read
 * «{{title}}» удалено in his own history: the line still says that a work was
 * deleted, and the braces only say that whoever wrote the line lost the name.
 * Rows already written cannot get the value back, so the reading side is the
 * only place this can be fixed at all.
 *
 * The quotes go with the hole: «» left standing empty reads as a work whose
 * name is blank, rather than one whose name was never kept.
 *
 * A warning that a release is not ready carries what it lacks, as the
 * checklist's needs (v0.111), and they are said after the sentence in the
 * words the chip says them in - a role and a field by the profile's names,
 * which is why the profile is asked for. A line written before the needs
 * rode with it says what it always said.
 *
 * The keys a line keeps - a status, a role, a door, a tier - are said in the
 * profile's words, and a day as a date (v0.198, `lib/keysInWords`): the history
 * read "is released now - it was scheduled" beside a card saying "Released".
 */
export function sentence(entry: JournalEntry, t: TFunction, config: ProfileConfig): string {
  const key = `journal.${entry.action}`
  const params = wordedParams(entry, config)
  // An undo's line keeps the key of what it took back - `undo.work.update`,
  // `undo.gesture.keepProposal` - and is said in the window's language, as
  // the toast says it: the history read "Took back undo.work.update".
  if (entry.action.startsWith('undo.done') && typeof params.action === 'string') {
    params.action = t(params.action)
  }
  const said = t(key, params)
  if (said === key) return entry.action

  // Replace and compare, rather than `test` and then replace: a global regex
  // carries `lastIndex` between calls, so testing first would skip every
  // other line it was asked about.
  const filled = said.replace(UNFILLED, ' ')
  const line = filled === said ? said : filled.replace(/\s+/g, ' ').trim()
  const gaps = gapsOf(entry, t, config)
  return gaps === null ? line : `${line} ${gaps}`
}

/**
 * What a warning says a release lacked, and the release it is read against,
 * or null for a line that carries none. What the backend wrote is the
 * checklist's own `Need`, key for key; the work's kind and the door ride
 * beside it, for the names of a role and a field.
 */
export function lackingOf(entry: JournalEntry): { gaps: Need[]; owner: NeedOwner } | null {
  const needs = entry.params.needs
  if (!Array.isArray(needs) || needs.length === 0) return null
  return {
    gaps: needs as unknown as Need[],
    owner: { work_kind: String(entry.params.kind ?? ''), kind: String(entry.params.door ?? '') },
  }
}

/** "Missing: lyrics, a cover" for a line that carries a release's gaps. */
function gapsOf(entry: JournalEntry, t: TFunction, config: ProfileConfig): string | null {
  const lacking = lackingOf(entry)
  if (lacking === null) return null
  // Unread, the line is still a reminder, and what was silenced since is not
  // said (v0.268). Seen, it is history, and says what was missing then.
  const gaps =
    entry.read_at === null
      ? lacking.gaps.filter((need) => !isQuiet(config, lacking.owner.work_kind, need))
      : lacking.gaps
  if (gaps.length === 0) return null
  const list = gaps.map((need) => sayNeed(need, config, lacking.owner, t))
  return t('calendar.notReadyHint', { list: list.join(', ') })
}

/**
 * Which tab of a work answers for a line of the journal.
 *
 * The action names it: a score was added on the scoring tab, a scene on the
 * board, a release in the calendar's own tab. Reading the prefix rather than
 * listing every action keeps a new `score.something` pointing at the right
 * place without anyone remembering to come back here; an action whose prefix
 * is not one of these opens the work where it opens by default.
 */
const TAB_FOR_ACTION: Record<string, Tab> = {
  score: 'score',
  version: 'versions',
  scene: 'scenes',
  // Its own tab since v0.73; the line used to open the storyboard.
  cut: 'cuts',
  release: 'overview',
  link: 'links',
  asset: 'files',
  // The notes attached to a work are on its Conception tab since v0.99.
  note: 'conception',
  proposal: 'assistant',
  assistant: 'assistant',
  tier: 'score',
}

/** Where a line points, or null when it is not about one work. */
export function destinationOf(entry: JournalEntry): string | null {
  if (entry.entity !== 'work' || entry.entity_id === null) return null
  const tab = TAB_FOR_ACTION[entry.action.split('.')[0] ?? '']
  return tab === undefined ? `/works/${entry.entity_id}` : `/works/${entry.entity_id}/${tab}`
}

/** The tile a line's glyph sits on, one tint per tone: the mockup's `.jic`. */
const TILE: Record<JournalTone, string> = {
  good: 'bg-good-soft text-good',
  accent: 'bg-accent-soft text-accent',
  warn: 'bg-warn-soft text-warn',
  dim: 'bg-soft text-dim',
}

/**
 * One line of history, in the mockup's anatomy: a tinted tile saying what
 * kind of thing happened, the sentence with a quieter line under it, and the
 * moment at the end.
 */
function Line({ entry }: { entry: JournalEntry }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const look = journalLook(entry)
  const to = destinationOf(entry)
  const said = sentence(entry, t, profile.config)

  // The quieter line: the area the line is about, and how many times it
  // happened. The count used to be a badge beside the sentence, which a long
  // sentence pushed out of sight; under it, it is always where the eye
  // finishes the line.
  const under = [
    look.kind === null ? null : t(look.kind),
    entry.occurrences > 1 ? t('journal.repeated', { count: entry.occurrences }) : null,
  ]
    .filter((part) => part !== null)
    .join(' · ')

  return (
    <ListRow
      render={<li />}
      // Marked on the way back from where it leads (v0.194).
      data-goes={to ?? undefined}
      // The dot is placed against the row, in its left padding.
      className="relative items-start"
      start={
        <>
          {/* A dot rather than a word: the feed is scanned, not read. It
              marks the warnings nobody has marked seen - the ones the
              filter above counts. */}
          {needsALook(entry) && (
            <span className="absolute top-4 left-1 size-1.5 rounded-full bg-accent forced-datum">
              <span className="sr-only">{t('journal.unreadOnly')}</span>
            </span>
          )}
          <span
            aria-hidden
            className={cn('grid size-6.5 place-items-center rounded-md', TILE[look.tone])}
          >
            <look.glyph className="size-3.5" />
          </span>
        </>
      }
      description={under === '' ? undefined : under}
      end={
        <time dateTime={entry.created_at} title={entry.created_at} className="font-mono text-2xs">
          {formatStamp(entry.created_at)}
        </time>
      }
    >
      {/* A line about a work opens that work, on the tab the line is about:
          reading "scored 78" and then hunting the catalogue for the song it
          was about is the walk the owner asked to be rid of. A line about
          nothing in particular stays plain text rather than becoming a link
          that goes nowhere. */}
      {to === null ? (
        <span className="font-semibold" title={said}>
          {said}
        </span>
      ) : (
        <Link to={to} title={said} className="font-semibold text-text no-underline hover:underline">
          {said}
        </Link>
      )}
    </ListRow>
  )
}

/** The lines themselves, given entries someone else fetched. What an empty
 *  feed says is the caller's: it differs per surface. */
export function JournalLines({ entries }: { entries: JournalEntry[] }) {
  return (
    <ul className="flex flex-col">
      {entries.map((entry) => (
        <Line key={entry.id} entry={entry} />
      ))}
    </ul>
  )
}

/** The chip a line's area is named in, one tint per tone - the tile's tints,
 *  in the mockup's `.chip.acc`/`.good`/`.warn` and a plain one. */
const CHIP: Record<JournalTone, NonNullable<ChipProps['variant']>> = {
  good: 'good',
  accent: 'accent',
  warn: 'warn',
  dim: 'outline',
}

/**
 * The chip naming the area a line of the journal is about, in its tone - how
 * a line stands among the moments of a work's axis, where every line is
 * about the same work and the area is the one thing left to tell them apart
 * by. An action no area claims has none, rather than one that names nothing.
 */
export function JournalChip({ entry }: { entry: JournalEntry }) {
  const { t } = useTranslation()
  const look = journalLook(entry)
  if (look.kind === null) return null
  return <Chip variant={CHIP[look.tone]}>{t(look.kind)}</Chip>
}
