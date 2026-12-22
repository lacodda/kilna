import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { ScoredWork } from '@/lib/api/types'
import { coverStyle } from '@/lib/cover'
import { queries } from '@/lib/query/queries'
import { useCovers } from '@/lib/useCovers'
import { cn } from '@/lib/utils'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { stageAt } from '@/lib/stages'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { ComboboxGroupLabel } from '@/components/ui/combobox'
import { RepeatWarning } from '@/components/RepeatWarning'
import { StageDial } from '@/components/StageDial'
import {
  CommandPalette as Palette,
  CommandPaletteEmpty,
  CommandPaletteGroup,
  CommandPaletteInput,
  CommandPaletteItem,
  CommandPaletteList,
  CommandPalettePopup,
  CommandPaletteRow,
  commandPaletteItemVariants,
} from '@/components/ui/command-palette'

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** What the chosen work is for; the dialog closes itself afterwards. */
  onPick: (work: ScoredWork) => void
  /** The day being filled, shown so it is obvious what is being answered. */
  title: string
  /** Only works of these kinds are offered, and only these kinds stand as
   *  chips - a comment is filed under a publication, never under a song. */
  kinds?: readonly string[]
  /** The day the work is chosen for, when it is chosen for one: what the
   *  highlighted work's song would repeat on it is said at the foot, before
   *  it is picked (ADR 0054). */
  day?: string
  /** Works listed first, in a group of their own: the ones with a release
   *  that only waits for a day. */
  waiting?: ReadonlySet<string>
}

/**
 * Choosing a work that already exists, by name or by eye.
 *
 * The calendar's plus used to open the dialog for MAKING a work, which is
 * almost never what putting something in the calendar means: the song exists,
 * and the question is which of four hundred goes out on Friday. So this asks
 * that question instead — a box to type a name into, the kinds along the top,
 * and the stage against each row so what is nearly ready is visible without
 * opening anything.
 *
 * It is the palette's own component, not a second one that looks like it: the
 * arrows, Enter, Escape, the highlight and the scrolling are all already
 * there. Only the list underneath is different — the catalogue rather than the
 * search index, because a work with no text in it yet still has to be
 * schedulable, and the search index only knows what has been written.
 */
export function PickWorkDialog({ open, onOpenChange, onPick, title, kinds, day, waiting }: Props) {
  return open ? (
    <Contents
      onOpenChange={onOpenChange}
      onPick={onPick}
      title={title}
      kinds={kinds}
      day={day}
      waiting={waiting}
    />
  ) : null
}

function Contents({ onOpenChange, onPick, title, kinds, day, waiting }: Omit<Props, 'open'>) {
  const { t } = useTranslation()
  const profile = useProfile()
  const [query, setQuery] = useState('')
  const [kind, setKind] = useState<string | null>(null)
  // The row under the highlight - the one Enter or a press would take - for
  // the warning at the foot.
  const [highlighted, setHighlighted] = useState<string | null>(null)

  const rows = useQuery(queries.catalogue())

  // Filtering here rather than in SQL: the catalogue is one query the app
  // already holds, and four hundred titles filter faster than a round trip.
  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase()
    const found = (rows.data ?? []).filter(
      (row) =>
        (kinds === undefined || kinds.includes(row.kind)) &&
        (kind === null || row.kind === kind) &&
        row.title.toLowerCase().includes(needle),
    )
    // The waiting ones first, so the cut takes none of them.
    const [first, rest] = [true, false].map((want) =>
      found.filter((row) => (waiting?.has(row.work_id) ?? false) === want),
    )
    return [...first!, ...rest!].slice(0, 200)
  }, [rows.data, query, kind, kinds, waiting])

  // The work the foot speaks of: the row under the highlight, or - while a
  // name is typed and the highlight has not caught up, or the list was
  // narrowed from under it - the first match, the one Enter takes.
  const asked =
    highlighted !== null && shown.some((row) => row.work_id === highlighted)
      ? highlighted
      : query.trim() === ''
        ? null
        : (shown[0]?.work_id ?? null)

  const groups = useMemo(
    () =>
      [true, false]
        .map((waits) => ({
          waits,
          items: shown.filter((row) => (waiting?.has(row.work_id) ?? false) === waits),
        }))
        .filter((group) => group.items.length > 0),
    [shown, waiting],
  )

  const nothing = rows.isPending
    ? t('search.searching')
    : query.trim() === ''
      ? t('pick.empty')
      : t('search.nothing', { query })

  return (
    <Palette
      items={groups}
      // The filtering is done above, against the kind as well as the text;
      // Base UI would otherwise narrow the same rows a second time by title
      // alone and undo the kind.
      filter={null}
      open
      // The first match stands highlighted as the name is typed, so Enter
      // takes it: typing a title and pressing Enter closed the palette with
      // nothing picked (found by the live run of v0.95).
      autoHighlight
      onOpenChange={(next) => {
        if (!next) onOpenChange(false)
      }}
      onValueChange={(row: ScoredWork | null) => {
        if (row !== null) {
          onPick(row)
          onOpenChange(false)
        }
      }}
      isItemEqualToValue={(a: ScoredWork, b: ScoredWork) => a.work_id === b.work_id}
      onItemHighlighted={(row: ScoredWork | undefined) => setHighlighted(row?.work_id ?? null)}
    >
      <CommandPalettePopup aria-label={title}>
        <CommandPaletteInput
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t('pick.placeholder')}
          aria-label={title}
          hint="Escape"
        />

        {/* The kinds as chips rather than a dropdown: there are four of them,
            and a menu that has to be opened to see four things is a menu in
            the way. One at a time, and pressing the one that is on lets it
            go - the group then holds nothing, which is "any kind" again. */}
        <div className="border-b border-line px-3 py-2">
          <ChipGroup
            aria-label={t('works.kind')}
            value={[kind ?? ANY_KIND]}
            onValueChange={(next) => {
              const picked = next[0]
              setKind(picked === undefined || picked === ANY_KIND ? null : picked)
            }}
          >
            <Chip value={ANY_KIND}>{t('pick.anyKind')}</Chip>
            {profile.config.work_kinds
              .filter((entry) => kinds === undefined || kinds.includes(entry.key))
              .map((entry) => (
                <Chip key={entry.key} value={entry.key}>
                  {sayLabel(entry.label)}
                </Chip>
              ))}
          </ChipGroup>
        </div>

        <CommandPaletteEmpty className="px-4 py-6 text-center text-xs text-faint">
          {nothing}
        </CommandPaletteEmpty>

        {/* The list is the one box that scrolls, as in the palette: inside a
            scrolling column of its own it stopped the wheel (v0.90.1). */}
        <CommandPaletteList className="min-h-0 flex-1 py-2.5">
          {(group: { waits: boolean; items: ScoredWork[] }) => (
            <CommandPaletteGroup key={group.waits ? 'waiting' : 'rest'} items={group.items}>
              <ComboboxGroupLabel className="px-3.5 pt-2 pb-1 tracking-caption">
                {t(group.waits ? 'pick.waiting' : 'pick.group', { count: group.items.length })}
              </ComboboxGroupLabel>

              {group.items.map((row) => (
                <Row key={row.work_id} row={row} />
              ))}
            </CommandPaletteGroup>
          )}
        </CommandPaletteList>

        {/* What the highlighted work would repeat on the day, where the eye
            ends the list: a warning before it is picked, never a refusal. It
            draws nothing - and takes no room - for a work that repeats
            nothing. */}
        {day !== undefined && (
          <RepeatWarning
            landing={asked === null ? null : { work: asked }}
            day={day}
            className="shrink-0 border-t border-line px-4 py-2"
          />
        )}
      </CommandPalettePopup>
    </Palette>
  )
}

/** One work, with the stage it has reached beside it. */
function Row({ row }: { row: ScoredWork }) {
  const profile = useProfile()
  const covers = useCovers(24)
  const stop = stageAt(profile.config, row.stage)

  return (
    <CommandPaletteItem
      value={row}
      className={cn(commandPaletteItemVariants(), 'mx-1.5 pr-3 data-[highlighted]:bg-accent-soft')}
    >
      <CommandPaletteRow
        icon={
          <span
            aria-hidden
            className="size-6 shrink-0 rounded-md"
            style={coverStyle(row.work_id, covers.get(row.work_id))}
          />
        }
        hint={
          // What says "nearly out" at a glance, which is the whole reason for
          // choosing from here rather than from a list of names.
          stop === undefined ? undefined : sayLabel(stop.label)
        }
      >
        <b className="block truncate text-sm font-medium">{row.title}</b>
      </CommandPaletteRow>
      <StageDial stage={stop} size={14} className="shrink-0" />
    </CommandPaletteItem>
  )
}

/** The chip standing for "no kind chosen". A chip in a group needs a value,
 * and Base UI swaps an empty string for a generated id; the leading space
 * keeps it from ever meeting a profile's own kind key. */
const ANY_KIND = ' any'
