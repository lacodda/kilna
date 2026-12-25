import { useMemo, useRef, useState, type SyntheticEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { Pin, PinOff } from 'lucide-react'
import type { Hit, HitKind } from '@/lib/api/types'
import { coverStyle } from '@/lib/cover'
import { cardKindsOf } from '@/lib/canon'
import { hrefOfHit } from '@/lib/hits'
import { useProfile } from '@/lib/useProfile'
import { hitWords } from '@/lib/keysInWords'
import { useCovers } from '@/lib/useCovers'
import { useDebounced } from '@/lib/useDebounced'
import { PINNED_MOST, togglePinned, usePinned } from '@/lib/pinned'
import { say } from '@/lib/toast'
import { queries } from '@/lib/query/queries'
import { loadRecent } from '@/lib/recent'
import { strictnessStatus } from '@/lib/register'
import { cn } from '@/lib/utils'
import {
  CommandPalette as Palette,
  CommandPaletteEmpty,
  CommandPaletteGroup,
  CommandPaletteGroupLabel,
  CommandPaletteInput,
  CommandPaletteItem,
  CommandPaletteList,
  CommandPalettePopup,
  CommandPaletteRow,
  commandPaletteItemVariants,
} from '@/components/ui/command-palette'
import {
  groupCommands,
  matchCommands,
  useCommandList,
  type ListedCommand,
} from '@/components/ui/commands'
import { Button } from '@/components/ui/button'
import { Kbd } from '@/components/ui/kbd'
import { StatusDot } from '@/components/ui/status-dot'
import { JUMP } from '@/lib/trail'

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** How many of the works opened lately stand in the empty box: the actions
 *  under them are to be seen too. All of them are in the title bar. */
const RECENT_SHOWN = 6

/** The order the groups of hits appear in, coarsest first. */
const GROUPS: HitKind[] = ['work', 'version', 'note', 'term', 'fact', 'comment', 'message']

/** A row of the palette: something found, or something to do. `id` is unique
 *  across both, and is what the highlight compares by. */
type Entry =
  { type: 'hit'; id: string; hit: Hit } | { type: 'command'; id: string; command: ListedCommand }

/** How many letters make a name rather than the start of any word, and how
 *  many commands so named stand over what the search finds. */
const NAMING = 2
const NAMED_MOST = 3

/** One captioned group of rows, in the shape Base UI reads a grouped list in. */
interface Group {
  id: string
  label: string
  items: Entry[]
}

const hitEntry = (hit: Hit): Entry => ({
  type: 'hit',
  id: `hit-${hit.kind}-${hit.entity_id}-${hit.rank}`,
  hit,
})

const commandEntry = (command: ListedCommand): Entry => ({
  type: 'command',
  id: `command-${command.id}`,
  command,
})

/**
 * One box that finds anything, and does the few things the shell does.
 *
 * What it finds is for recognising something you already know exists - a song
 * whose title you half remember, a line you wrote last month - so it shows a
 * few hits per kind rather than everything, and every hit opens where it lives
 * (`hrefOfHit`). Under the hits are the commands, read from dowel's list -
 * the one the keyboard and the sheet of shortcuts read too (wish 4308), so a
 * row's keys are the keys that work: Actions - a new work, the theme, the
 * menu, the shortcuts, and for an open work its score and its release -
 * Screens, every door of the rail with the `G` sequence that opens it, and
 * the ways of moving about. Opened on nothing, the palette is a list of what
 * can be done; typed into, the same list narrows, and a command whose name
 * begins with what was typed stands over the hits.
 */
export function CommandPalette({ open, onOpenChange }: Props) {
  // Mounted only while open, so every visit starts from an empty box: the
  // palette is somewhere you pass through, not somewhere you return to with
  // your last query still in it.
  return open ? <Contents onOpenChange={onOpenChange} /> : null
}

function Contents({ onOpenChange }: { onOpenChange: (open: boolean) => void }) {
  const covers = useCovers(24)
  const { t } = useTranslation()
  // A note of a kind of card opens on the Canon screen, where it lives.
  const cardKinds = cardKindsOf(useProfile().config)
  const navigate = useNavigate()
  const [query, setQuery] = useState('')
  // What can be run from a list: declared with something to run, enabled,
  // and not tied to where the focus is.
  const commands = useCommandList().filter((command) => command.run !== undefined)

  // The query trails the keystrokes: typing is faster than SQLite is slow, but
  // not by much once a workspace has a few hundred bodies in it. The actions
  // and screens are matched against the same settled query, so the list
  // changes once per pause rather than twice.
  const settled = useDebounced(query, 140)
  const empty = settled.trim() === ''

  const hits = useQuery({ ...queries.search(settled), enabled: !empty })

  // What the empty box offers first: the works opened lately. Read once, when
  // the palette mounts, so the list cannot shuffle under the cursor while it
  // is being read - the palette is mounted only while open, so every visit is
  // a fresh read anyway.
  const recent = useMemo(() => loadRecent().slice(0, RECENT_SHOWN), [])

  const found = useMemo<Group[]>(() => {
    // The thing being worked on is nearly always one of the last few opened,
    // and recognising a name is faster than typing it.
    //
    // Recent works are shaped as hits rather than drawn separately so that
    // the arrows, Enter, the highlight and the opening are the ones the
    // palette already has. A second list beside the first would need all of
    // it again.
    if (empty) {
      if (recent.length === 0) return []
      return [
        {
          id: 'recent',
          label: t('search.group.recent'),
          items: recent.map((entry, at) =>
            hitEntry({
              kind: 'work',
              entity_id: entry.id,
              work_id: entry.id,
              work_title: entry.title,
              title: entry.title,
              // Kept by its name alone: what kind it is is not remembered.
              about: { type: 'work', kind: '', status: '' },
              rank: recent.length - at,
            }),
          ),
        },
      ]
    }

    // Hits arrive grouped by kind already; this fixes the order they are
    // shown in, which is also the order the arrow keys walk.
    const data = hits.data ?? []
    return GROUPS.map((kind) => ({
      id: kind,
      label: t(`search.group.${kind}`),
      items: data.filter((hit) => hit.kind === kind).map(hitEntry),
    })).filter((group) => group.items.length > 0)
  }, [empty, hits.data, recent, t])

  // The commands under the headings they declare, in the palette's order:
  // what to do, where to go, how to move about - any heading the palette
  // does not know after those.
  const order = [t('search.group.action'), t('search.group.screen'), t('keys.group.moving')]
  const rank = (group: string | undefined) => {
    const at = order.indexOf(group ?? '')
    return at === -1 ? order.length : at
  }
  const grouped = (id: string, listed: ListedCommand[]) =>
    groupCommands(listed)
      .sort((left, right) => rank(left.group) - rank(right.group))
      .map((entry): Group => ({
        id: `${id}-${entry.group ?? ''}`,
        label: entry.group ?? t('search.group.action'),
        items: entry.commands.map(commandEntry),
      }))

  // A command called what was typed stands over the hits (v1.37): under them
  // the Calendar was the twenty-fifth row for "calend", past the end of the
  // list, and the search read as not knowing the screen.
  const matched = matchCommands(settled, commands)
  const typed = settled.trim().toLowerCase()
  const named =
    typed.length < NAMING
      ? []
      : matched
          .filter((command) => command.label.toLowerCase().startsWith(typed))
          .slice(0, NAMED_MOST)
  const rest = matched.filter((command) => !named.includes(command))

  // The rest wait for the hits they stand under: shown before them, they
  // moved down the list under the pointer half a second later.
  const fresh: Group[] = [
    ...grouped('named', named),
    ...found,
    ...(!empty && hits.isPending ? [] : grouped('commands', rest)),
  ].filter((group) => group.items.length > 0)

  // The list keeps what it showed while what was typed is still being
  // answered (v0.201). Emptied between the typing and the answer, it took
  // the highlight with it: Base UI lights the first row once, as the query
  // changes, and a work found by the search came up with nothing lit - so
  // Enter closed the palette and opened nothing (live, 0.198).
  const answering = query !== settled || (!empty && hits.isPending)
  const [kept, setKept] = useState<{ key: string; groups: Group[] }>({ key: '', groups: [] })
  const key = fresh
    .map((group) => `${group.id}:${group.items.map((one) => one.id).join(',')}`)
    .join('|')
  if ((!answering || fresh.length > 0) && key !== kept.key) setKept({ key, groups: fresh })
  const groups = answering && fresh.length === 0 ? kept.groups : fresh

  const run = (entry: Entry) => {
    onOpenChange(false)
    // A jump, not a step from a place: the way back from what it opens is
    // the catalogue rather than whatever screen the search was opened on.
    if (entry.type === 'hit') navigate(hrefOfHit(entry.hit, cardKinds), { state: JUMP })
    else entry.command.run?.()
  }

  const pinned = usePinned()
  // The row the arrows stand on, for the key that pins it: the palette keeps
  // the highlight to itself.
  const lit = useRef<Entry | undefined>(undefined)
  const pin = (id: string) => {
    if (!togglePinned(id)) say.info(t('pinned.full', { count: PINNED_MOST }))
  }

  // What is shown while there is nothing to show: the wait, then the miss.
  // One line, because `Empty` must stay mounted for its announcement to fire
  // rather than be swapped in and out. An empty box always has actions and
  // screens to list, so it never gets here.
  const nothing = hits.isPending ? t('search.searching') : t('search.nothing', { query: settled })

  return (
    <Palette
      items={groups}
      // The searching is the server's, and the matching of the actions and
      // screens is `matchCommands`. Base UI would otherwise filter the rows a
      // second time against the same query, by label alone - and drop every
      // hit that matched on a body it cannot see.
      filter={null}
      // What was typed has an answer at the top, lit, and Enter opens it
      // (v0.198): the footer promised "Enter to open" and Enter closed the
      // palette with nothing opened until an arrow had lit a row first.
      autoHighlight
      // The query is the palette's own, so the highlight knows when it
      // changed: a value set on the field alone went past it.
      inputValue={query}
      onInputValueChange={(next: string) => setQuery(next)}
      open
      onOpenChange={(next) => {
        if (!next) onOpenChange(false)
      }}
      onItemHighlighted={(entry: Entry | undefined) => {
        lit.current = entry
      }}
      onValueChange={(entry: Entry | null) => {
        if (entry !== null) run(entry)
      }}
      // A hit is an object, and two fetches never return the same one twice;
      // without this the highlight would compare by reference and never match.
      isItemEqualToValue={(a: Entry, b: Entry) => a.id === b.id}
    >
      {/* As tall as the window allows (v0.197): at 24rem an 800-pixel window
          showed seven of twenty-nine results, the rest behind a scroll. */}
      {/* As tall as the window leaves under it (v0.197): the list is what the
          palette is opened for. The registry's sizes stop at `lg`, so the
          height is said here rather than in its copy. */}
      <CommandPalettePopup
        size="lg"
        className="max-h-[min(44rem,var(--available-height))]"
        aria-label={t('search.title')}
      >
        <CommandPaletteInput
          placeholder={t('search.placeholder')}
          aria-label={t('search.title')}
          hint="Escape"
          onKeyDown={(event) => {
            // By the place of the key, so it is the same on any layout.
            const asked = event.code === 'KeyP' && (event.ctrlKey || event.metaKey)
            if (!asked || lit.current?.type !== 'command') return
            event.preventDefault()
            pin(lit.current.command.id)
          }}
        />

        <CommandPaletteEmpty className="px-4 py-6 text-center text-xs text-faint">
          {nothing}
        </CommandPaletteEmpty>

        {/* The list is the one box that scrolls. It stood in a scrolling
            column of its own until v0.90.1, too short to scroll inside it:
            the theme keeps every such box from passing the wheel on
            (`styles.css`), so the wheel stopped on it and only the bar moved
            the hits. */}
        <CommandPaletteList className="min-h-0 flex-1 py-2.5">
          {(group: Group) => (
            <CommandPaletteGroup key={group.id} items={group.items}>
              <CommandPaletteGroupLabel className="caption px-3.5 pt-2 pb-1">
                {group.label}
              </CommandPaletteGroupLabel>

              {/* Mapped by hand rather than through a second List: a List
                  is the `role="listbox"`, and there is one of those per
                  palette. Each row's place in the walk order is resolved by
                  the component from `value` and `isItemEqualToValue`. */}
              {group.items.map((entry) => (
                <CommandPaletteItem
                  key={entry.id}
                  value={entry}
                  className={cn(
                    commandPaletteItemVariants(),
                    'group/row mx-1.5 pr-3 data-[highlighted]:bg-accent-soft',
                  )}
                >
                  {entry.type === 'hit' ? (
                    <HitRow hit={entry.hit} cover={covers.get(entry.hit.work_id ?? '')} />
                  ) : (
                    <CommandRow
                      command={entry.command}
                      pinned={pinned.includes(entry.command.id)}
                      onPin={() => pin(entry.command.id)}
                    />
                  )}
                </CommandPaletteItem>
              ))}
            </CommandPaletteGroup>
          )}
        </CommandPaletteList>

        <div className="flex gap-3.5 border-t border-line px-4 py-2 font-mono text-xs text-faint">
          <span>{t('search.navigate')}</span>
          <span>{t('search.openHit')}</span>
          <span>{t('search.close')}</span>
          <span className="ml-auto">{t('pinned.key')}</span>
        </div>
      </CommandPalettePopup>
    </Palette>
  )
}

/** A thing found: its work's cover, what it is, and where it came from - in
 *  the profile's words, not its keys (v0.198). */
function HitRow({ hit, cover }: { hit: Hit; cover: string | undefined }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  return (
    <CommandPaletteRow
      icon={
        // A term has no cover: it wears the dot its row in the register does,
        // and the hint at the end of the row says the same in words.
        hit.about.type === 'term' ? (
          <span aria-hidden className="grid size-6 shrink-0 place-items-center">
            <StatusDot
              status={
                hit.about.strictness === null ? 'neutral' : strictnessStatus(hit.about.strictness)
              }
              label={
                hit.about.strictness === null
                  ? t('register.notSpent')
                  : t(`register.strictnesses.${hit.about.strictness}`)
              }
            />
          </span>
        ) : (
          <span
            aria-hidden
            className="size-6 shrink-0 rounded-md"
            style={coverStyle(
              hit.work_id ?? hit.entity_id,
              hit.work_id === null ? undefined : cover,
            )}
          />
        )
      }
      hint={hitWords(hit.about, config, t)}
    >
      <span className="block truncate text-sm">{hit.title}</span>
      {/* Which work it came from matters most for a hit that is a line of
          text rather than a title. */}
      {hit.kind !== 'work' && hit.work_title !== '' && (
        <span className="block truncate text-xs text-faint">{hit.work_title}</span>
      )}
      {/* A work found by a field, a tag or its cover's words rather than its
          title says by what (v0.197), and so does a term found by a form of
          it or its topic. */}
      {(hit.kind === 'work' || hit.kind === 'term') && hit.excerpt !== undefined && (
        <span className="block truncate text-xs text-faint">{hit.excerpt}</span>
      )}
    </CommandPaletteRow>
  )
}

/** A press that is the pin's, and does not run the row it is on. */
const apart = (event: SyntheticEvent) => event.stopPropagation()

/** A thing to do: its glyph where a hit has its cover, its keys, and the pin
 *  that keeps it in the title bar (v1.30). */
function CommandRow({
  command,
  pinned,
  onPin,
}: {
  command: ListedCommand
  pinned: boolean
  onPin: () => void
}) {
  const { t } = useTranslation()
  const keys = command.keys[0]
  return (
    <CommandPaletteRow
      icon={
        <span
          aria-hidden
          className="grid size-6 shrink-0 place-items-center text-faint [&_svg]:size-4"
        >
          {command.icon}
        </span>
      }
      hint={
        <span className="flex items-center gap-2">
          {keys !== undefined && <Kbd keys={keys} aria-hidden />}
          <Button
            variant="icon"
            size="icon-sm"
            // The arrows walk the rows, and the row's pin has its key.
            tabIndex={-1}
            aria-pressed={pinned}
            aria-label={t(pinned ? 'pinned.unpin' : 'pinned.pin')}
            title={t(pinned ? 'pinned.unpin' : 'pinned.pin')}
            className={cn(!pinned && 'opacity-0 group-hover/row:opacity-100')}
            onPointerDown={apart}
            onMouseDown={(event) => {
              apart(event)
              // The hand stays in the box.
              event.preventDefault()
            }}
            onMouseUp={apart}
            onClick={(event) => {
              apart(event)
              onPin()
            }}
          >
            {pinned ? <PinOff aria-hidden /> : <Pin aria-hidden />}
          </Button>
        </span>
      }
    >
      <span className="block truncate text-sm">{command.label}</span>
    </CommandPaletteRow>
  )
}
