import { useState, type ReactNode } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import type { Applied, Proposal, ProposedPlaylist } from '@/lib/api/types'
import { sayReason } from '@/lib/errors'
import { formatDay } from '@/lib/format'
import { partsOf, saidOf, type EntryParts, type ProposedPlaces } from '@/lib/proposedPlaylists'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { ProposalCard } from '@/features/assistant/ProposalCard'

interface Props {
  messageId: string
  proposal: Extract<Proposal, { kind: 'playlists' }>
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
}

/** How many releases of a playlist are drawn before the rest are asked for:
 *  eight playlists of twenty are read by their names first. */
const FIRST = 6

/** What of a card is ticked, and how a part of it is. */
interface Choice {
  has: (item: string) => boolean
  /** The boxes are gone once it is answered; what was left out is struck. */
  answered: boolean
  set: (items: readonly string[], on: boolean) => void
}

/**
 * Playlists an agent proposed (v0.252, ADR 0147): new ones, changes of the
 * ones there are, and the releases that go in each and out of it.
 *
 * Ninety songs sorted over eight playlists are one card, kept whole or down
 * to a release: one song in the wrong place must not cost the others theirs.
 * The box by a playlist's name stands for everything under it; a new one is
 * made when anything of it is kept. All of it is one gesture to undo.
 */
export function ProposedPlaylists({ messageId, proposal, applied, dismissed }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { playlists, dropped = [] } = proposal.package
  const entries = playlists.map((entry, index) => ({ entry, parts: partsOf(entry, index) }))
  const all = entries.flatMap(({ parts }) => parts.items)
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set(all))
  const whole = ticked.size === all.length
  const touched = entries.filter(({ parts }) => parts.items.some((item) => ticked.has(item)))

  const keep = useApplyProposal({
    messageId,
    message: t('assistant.playlists.done', { count: touched.length }),
    gesture: true,
    refresh: [...refresh.playlist, keys.pendingProposals],
  })

  const kept = applied?.chosen
  const choice: Choice = {
    has: (item) => (applied === null ? ticked.has(item) : kept == null || kept.includes(item)),
    answered: applied !== null || dismissed,
    set: (items, on) => {
      const next = new Set(ticked)
      for (const item of items) {
        if (on) next.add(item)
        else next.delete(item)
      }
      setTicked(next)
    },
  }
  const made = applied?.playlists ?? []

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.playlists.title')}
      figure={String(playlists.length)}
      applied={applied}
      dismissed={dismissed}
      applyLabel={t(whole ? 'assistant.playlists.keepAll' : 'assistant.playlists.keepTicked')}
      applying={keep.isPending || ticked.size === 0}
      onApply={() => keep.mutate(whole ? undefined : { items: all.filter((i) => ticked.has(i)) })}
      appliedLabel={t('assistant.playlists.mark')}
      afterApplied={
        <Button
          size="sm"
          variant="link"
          onClick={() =>
            void navigate(made.length === 1 ? `/playlists/${made[0] ?? ''}` : '/playlists')
          }
        >
          {t(made.length === 1 ? 'playlists.open' : 'playlists.all')}
        </Button>
      }
      warnings={dropped.map(sayReason)}
    >
      <ul className="flex flex-col gap-3">
        {entries.map(({ entry, parts }, index) => (
          // An entry has no id of its own: two may be of one playlist.
          <Entry key={index} entry={entry} parts={parts} choice={choice} />
        ))}
      </ul>
    </ProposalCard>
  )
}

/** One playlist: its name with the box for all of it, what is said of it, the
 *  releases that go in and out, and the order. */
function Entry({
  entry,
  parts,
  choice,
}: {
  entry: ProposedPlaylist
  parts: EntryParts
  choice: Choice
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { playlist_id: id } = entry
  const taken = parts.items.filter(choice.has).length
  const said = saidOf(entry, t)
  return (
    <li aria-label={entry.title} className="flex flex-col gap-1.5">
      <div className="flex min-w-0 items-baseline gap-2">
        {!choice.answered && (
          <Checkbox
            checked={taken === parts.items.length}
            indeterminate={taken > 0 && taken < parts.items.length}
            onCheckedChange={(on) => choice.set(parts.items, on)}
            aria-label={t('assistant.playlists.keepOne', { title: entry.title })}
            className="self-center"
          />
        )}
        {id === undefined ? (
          <b
            className={cn(
              'min-w-0 truncate text-sm font-semibold selectable',
              choice.answered && taken === 0 ? 'text-faint line-through' : 'text-text',
            )}
          >
            {entry.title}
          </b>
        ) : (
          <Button
            variant="link"
            className="h-auto min-w-0 truncate text-sm font-semibold text-text"
            onClick={() => void navigate(`/playlists/${id}`)}
          >
            {entry.title}
          </Button>
        )}
        {id === undefined && (
          <span className="shrink-0 text-good">{t('assistant.playlists.isNew')}</span>
        )}
      </div>

      {parts.words !== null && said.length > 0 && (
        <Line item={parts.words} label={t('assistant.playlists.words')} choice={choice}>
          <dl className="grid min-w-0 flex-1 grid-cols-[auto_1fr] gap-x-2.5 gap-y-0.5">
            {said.map((one) => (
              <div key={one.key} className="contents">
                <dt className="text-faint">{one.label}</dt>
                <dd className="min-w-0 whitespace-pre-wrap text-text selectable">
                  {one.was !== null && (
                    <span className="mr-1.5 text-faint line-through">{one.was}</span>
                  )}
                  {one.becomes ??
                    (one.was === null ? null : (
                      <span className="text-dim">{t('releases.proposals.cleared')}</span>
                    ))}
                </dd>
              </div>
            ))}
          </dl>
        </Line>
      )}
      {parts.places.map((part) => (
        <Places key={part.kind} part={part} choice={choice} />
      ))}
      {parts.order !== null && (
        <Line item={parts.order} label={t('assistant.playlists.order')} choice={choice}>
          <span className="min-w-0 flex-1 text-text">
            <span className="mr-1.5 text-faint">{t('assistant.playlists.order')}</span>
            {(entry.by_hand ?? []).map((place) => place.title).join(' · ')}
          </span>
        </Line>
      )}
    </li>
  )
}

/** A part kept or left by a box of its own. */
function Line({
  item,
  label,
  choice,
  children,
}: {
  item: string
  label: string
  choice: Choice
  children: ReactNode
}) {
  const has = choice.has(item)
  return (
    <div
      className={cn('flex min-w-0 items-start gap-2', choice.answered && !has && 'line-through')}
    >
      {!choice.answered && (
        <Checkbox
          checked={has}
          onCheckedChange={(on) => choice.set([item], on)}
          aria-label={label}
          className="mt-0.5"
        />
      )}
      {children}
    </div>
  )
}

/** The releases that go in, or out: the first of them, and the rest asked
 *  for. */
function Places({ part, choice }: { part: ProposedPlaces; choice: Choice }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const [open, setOpen] = useState(false)
  const { kind, places } = part
  const shown = open ? places : places.slice(0, FIRST)
  const name = t(`assistant.playlists.${kind}`, { count: places.length })
  return (
    <section aria-label={name} className="flex flex-col gap-0.5">
      <span className={kind === 'add' ? 'text-good' : 'text-bad'}>{name}</span>
      <ul className="flex flex-col gap-0.5">
        {shown.map(({ item, place }) => (
          <li key={item}>
            <Line
              item={item}
              label={t('assistant.playlists.keepOne', { title: place.title })}
              choice={choice}
            >
              <Button
                variant="link"
                className="h-auto min-w-0 flex-1 justify-start truncate text-xs text-text"
                onClick={() => void navigate(`/works/${place.work_id}`)}
              >
                {place.title}
              </Button>
              {place.day !== undefined && (
                <span className="shrink-0 text-faint tabular-nums">{formatDay(place.day)}</span>
              )}
            </Line>
          </li>
        ))}
      </ul>
      {places.length > FIRST && (
        <Button
          size="xs"
          variant="ghost"
          className="self-start"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open
            ? t('assistant.playlists.fewer')
            : t('assistant.playlists.more', { count: places.length - FIRST })}
        </Button>
      )}
    </section>
  )
}
