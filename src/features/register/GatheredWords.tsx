import { useState, type ReactNode } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowUpRight, Ban, ChevronDown, ChevronRight, RefreshCw } from 'lucide-react'
import { createTerm, dismissGathered, recountGathered, restoreGathered } from '@/lib/api/register'
import type { GatheredWord, Gathering, Strictness, Workspace } from '@/lib/api/types'
import { updateProfileConfig } from '@/lib/api/workspace'
import { formatDay, formatTime } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { gathersWords, STRICTNESS, strictnessStatus } from '@/lib/register'
import { localDay, nearDays } from '@/lib/timeline'
import { say } from '@/lib/toast'
import { useKeptScroll } from '@/lib/trail'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { Pane } from '@/components/ui/frame'
import { ListRow, RowButton } from '@/components/ui/list-row'
import { SkeletonList } from '@/components/ui/skeleton'
import { StatusDot } from '@/components/ui/status-dot'
import { Switch } from '@/components/ui/switch'

/*
 * What the register gathered by itself (v1.38, ADR 0196): the words the works
 * lean on that nobody has said anything about, beside the terms and apart
 * from them. The person says what each one is - a term, as strict as they
 * like, or not a repeat - and it leaves the list for good.
 */

/** The works a card names before it is asked for all of them. */
const FIRST_WORKS = 8

/** Counts the texts now, whatever the background has counted. */
function useRecount() {
  const client = useQueryClient()
  return useAppMutation({
    mutationFn: recountGathered,
    failure: 'register.gathered.countFailed',
    refresh: [keys.register],
    onSuccess: (found) => client.setQueryData<Gathering>(keys.gathered, found),
  })
}

/** Turns the gathering on or off, and counts at once when it is turned on. */
function useGathers() {
  const client = useQueryClient()
  const profile = useProfile()
  const recount = useRecount()
  const keep = useAppMutation({
    // Made over the profile in the cache, as the dashboard's panels are: a
    // second change made while the first is on its way does not undo it.
    mutationFn: (on: boolean) => {
      const held = client.getQueryData<Workspace>(keys.workspace)?.profile
      const config = held?.id === profile.id ? held.config : profile.config
      const next = { ...config, gather_words: on ? undefined : false }
      client.setQueryData<Workspace>(keys.workspace, (current) =>
        current?.profile?.id === profile.id
          ? { ...current, profile: { ...current.profile, config: next } }
          : current,
      )
      return updateProfileConfig(profile.id, next)
    },
    failure: 'toast.profileSaveFailed',
    refresh: [...refresh.profile, keys.register],
    onSuccess: (_, on) => {
      if (on) recount.mutate()
    },
  })
  return { on: gathersWords(profile.config), set: keep.mutate }
}

/** When the texts were counted, what is new, and whether they are at all. */
export function GatheredLine({ gathering }: { gathering: Gathering | undefined }) {
  const { t } = useTranslation()
  const { on, set } = useGathers()
  const recount = useRecount()

  return (
    <div className="flex basis-full items-center gap-2 text-xs text-dim">
      <Button
        size="icon-sm"
        variant="icon"
        title={t('register.gathered.recount')}
        aria-label={t('register.gathered.recount')}
        disabled={!on || recount.isPending}
        onClick={() => recount.mutate()}
      >
        <RefreshCw aria-hidden className={cn(recount.isPending && 'animate-spin')} />
      </Button>
      <p className="min-w-0 flex-1" role="status">
        {!on
          ? t('register.gathered.off')
          : gathering !== undefined && <Counted gathering={gathering} />}
      </p>
      <Switch checked={on} onCheckedChange={(next) => set(next)}>
        {t('register.gathered.switch')}
      </Switch>
    </div>
  )
}

function Counted({ gathering }: { gathering: Gathering }) {
  const { t } = useTranslation()
  const at = gathering.counted_at
  if (at === null) return t('register.gathered.never')
  const fresh = gathering.words.filter((one) => one.fresh)
  const today = localDay(at) === nearDays().today
  return (
    <>
      {today
        ? t('register.gathered.countedAt', { time: formatTime(at), count: gathering.works })
        : t('register.gathered.countedOn', { day: formatDay(at), count: gathering.works })}
      {fresh.length + gathering.gone.length > 0 && (
        <>
          {' '}
          {t('register.gathered.week')}{' '}
          {fresh.length > 0 && (
            <span className="font-semibold text-text">
              {t('register.gathered.fresh', { count: fresh.length })}
            </span>
          )}
          {fresh.length > 0 && gathering.gone.length > 0 && ', '}
          {gathering.gone.length > 0 && (
            <span title={gathering.gone.join(', ')}>
              {t('register.gathered.gone', { count: gathering.gone.length })}
            </span>
          )}
          .
        </>
      )}
    </>
  )
}

/** The gathered words, the one in most works first, and under them the ones
 *  said not to be a repeat, to take that back. */
export function GatheredList({
  gathering,
  rows,
  open,
  onOpen,
}: {
  gathering: Gathering | undefined
  /** The words that match what was typed. */
  rows: readonly GatheredWord[]
  open: string | null
  onOpen: (word: string) => void
}) {
  const { t } = useTranslation()
  const on = gathersWords(useProfile().config)
  const kept = useKeptScroll('register.gathered')
  const { shown, sentinel } = useGrowingWindow(rows.length, 'register.gathered')

  return (
    <Pane label={t('register.facets.gathered')} bodyClassName="p-1.5" viewportRef={kept}>
      {gathering === undefined ? (
        <SkeletonList rows={6} />
      ) : (
        <>
          {rows.length === 0 && (
            <EmptyState
              plain
              variant={gathering.words.length > 0 ? 'filtered' : 'empty'}
              title={
                gathering.words.length > 0
                  ? t('register.noMatches')
                  : on && gathering.counted_at !== null
                    ? t('register.gathered.none')
                    : t('register.gathered.notCounted')
              }
              className="p-2"
            />
          )}
          <ul className="flex flex-col gap-0.5">
            {rows.slice(0, shown).map((one) => (
              <li key={one.stem}>
                <RowButton
                  selected={one.word === open}
                  onClick={() => onOpen(one.word)}
                  start={<GatheredDot />}
                  description={
                    one.times === null
                      ? undefined
                      : t('register.gathered.times', { count: Math.round(one.times) })
                  }
                  end={
                    <span title={t('register.gathered.inWorks', { count: one.works })}>
                      {one.works}
                    </span>
                  }
                >
                  {one.word}
                  {one.fresh && (
                    <span className="ml-1.5 text-xs font-semibold text-good">
                      {t('register.gathered.new')}
                    </span>
                  )}
                </RowButton>
              </li>
            ))}
            {shown < rows.length && <li ref={sentinel} aria-hidden className="h-8" />}
          </ul>
          {on && gathering.dismissed.length > 0 && <Dismissed words={gathering.dismissed} />}
        </>
      )}
    </Pane>
  )
}

/** A word nobody has spoken of yet: a dot with nothing in it. */
export function GatheredDot({ size }: { size?: 'sm' }) {
  const { t } = useTranslation()
  return (
    <StatusDot
      status="neutral"
      size={size}
      label={t('register.gathered.unsaid')}
      className="border border-dim bg-transparent"
    />
  )
}

const intoView = (node: HTMLElement | null) => node?.scrollIntoView({ block: 'nearest' })

/** The words said not to be a repeat. Folded: they are out of the way, which
 *  is what was asked of them. */
function Dismissed({ words }: { words: readonly string[] }) {
  const { t } = useTranslation()
  const [open, setOpen] = useState(false)
  const restore = useAppMutation({
    mutationFn: (word: string) => restoreGathered(word),
    failure: 'register.gathered.saveFailed',
    refresh: refresh.term,
  })
  return (
    <section className="mt-1.5 border-t border-line px-1 pt-1.5">
      <Button size="xs" variant="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />}
        {t('register.gathered.dismissed', { count: words.length })}
      </Button>
      {open && (
        // At the end of a long list, where it would open under the edge.
        <ul ref={intoView} className="flex flex-wrap gap-1 px-1 pt-1">
          {words.map((word) => (
            <li key={word}>
              <Button
                size="xs"
                variant="soft"
                title={t('register.gathered.restore', { word })}
                aria-label={t('register.gathered.restore', { word })}
                disabled={restore.isPending}
                onClick={() => restore.mutate(word)}
              >
                {word}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

/**
 * One gathered word, open: how much of it there is, how it is said, what it
 * can be made, and where it stands.
 */
export function GatheredDetail({
  one,
  works,
  onSaid,
}: {
  one: GatheredWord
  /** How many texts were counted. */
  works: number
  /** The person said what the word is, and it left the list. */
  onSaid: () => void
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const kept = useKeptScroll('register.gathered.word')
  const card = useQuery(queries.gatheredCard(one.word))
  const [every, setEvery] = useState(false)

  const make = useAppMutation({
    mutationFn: (strictness: Strictness) => createTerm({ word: one.word, strictness }),
    failure: 'register.createFailed',
    refresh: refresh.term,
    onSuccess: (made) => {
      // Said and no more: the write puts its own way back on the line, which
      // is what a list gone through word by word needs.
      say.ok(t('register.created', { word: made.word }))
      onSaid()
    },
  })
  const dismiss = useAppMutation({
    mutationFn: () => dismissGathered(one.word),
    failure: 'register.gathered.saveFailed',
    refresh: refresh.term,
    onSuccess: () => {
      say.ok(t('register.gathered.dismissedOne', { word: one.word }))
      onSaid()
    },
  })
  const busy = make.isPending || dismiss.isPending
  const uses = card.data?.uses ?? []

  return (
    <Pane
      label={one.word}
      viewportRef={kept}
      bodyClassName="flex flex-col gap-3.5 px-4 py-3"
      head={
        <>
          <h2 className="text-lg font-semibold">{one.word}</h2>
          <span className="text-xs text-dim">{t('register.gathered.fromTexts')}</span>
        </>
      }
    >
      <p className="text-sm">
        {t('register.gathered.said', { count: works, works: one.works })}
        {one.times !== null &&
          ` ${t('register.gathered.saidTimes', { count: Math.round(one.times) })}`}
        {card.data !== undefined && card.data.forms.length > 1 && (
          <> {t('register.gathered.forms', { forms: card.data.forms.join(', ') })}</>
        )}
      </p>
      <div className="@container">
        <div
          role="group"
          aria-label={t('register.gathered.what')}
          className="grid grid-cols-4 gap-2 @max-xl:grid-cols-2"
        >
          {STRICTNESS.map((strictness) => (
            <Choice
              key={strictness}
              start={
                <StatusDot
                  status={strictnessStatus(strictness)}
                  label={t(`register.strictnesses.${strictness}`)}
                  aria-hidden
                />
              }
              title={t(`register.strictnesses.${strictness}`)}
              about={t(`register.gathered.choices.${strictness}`)}
              disabled={busy}
              onClick={() => make.mutate(strictness)}
            />
          ))}
          <Choice
            start={<Ban aria-hidden />}
            title={t('register.gathered.notRepeat')}
            about={t('register.gathered.choices.dismiss')}
            disabled={busy}
            onClick={() => dismiss.mutate()}
          />
        </div>
      </div>
      <p className="text-xs text-dim">{t('register.gathered.until')}</p>

      <section className="flex flex-col gap-2">
        <h3 className="caption">{t('register.where')}</h3>
        {card.isPending ? (
          <SkeletonList rows={3} />
        ) : uses.length === 0 ? (
          <EmptyState plain title={t('register.whereNone')} className="p-2" />
        ) : (
          <ul className="rounded-md border border-line">
            {(every ? uses : uses.slice(0, FIRST_WORKS)).map((use) => (
              <ListRow
                key={use.work_id}
                render={<li />}
                end={<span className="tabular-nums">×{use.found}</span>}
              >
                <Button
                  variant="link"
                  className="min-w-0"
                  onClick={() => void navigate(`/works/${use.work_id}`)}
                >
                  <span className="truncate">{use.title}</span>
                  <ArrowUpRight aria-hidden />
                </Button>
              </ListRow>
            ))}
          </ul>
        )}
        {!every && uses.length > FIRST_WORKS && (
          <Button className="self-start" onClick={() => setEvery(true)}>
            {t('register.gathered.all', { count: uses.length })}
          </Button>
        )}
      </section>
    </Pane>
  )
}

/** One thing a gathered word can be: what it is called, and what it means. */
function Choice({
  start,
  title,
  about,
  disabled,
  onClick,
}: {
  start: ReactNode
  title: string
  about: string
  disabled: boolean
  onClick: () => void
}) {
  return (
    <Button
      variant="ghost"
      disabled={disabled}
      onClick={onClick}
      className="h-auto min-w-0 flex-col items-start gap-0.5 px-2.5 py-2 text-left whitespace-normal"
    >
      <span className="flex items-center gap-1.5 text-sm font-semibold text-text">
        {start}
        {title}
      </span>
      <span className="text-xs font-normal text-dim">{about}</span>
    </Button>
  )
}
