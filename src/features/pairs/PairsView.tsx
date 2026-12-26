import { useState } from 'react'
import { useNavigate, useParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowDownUp, Undo2 } from 'lucide-react'
import { answerPair } from '@/lib/api/pairs'
import { lastUndoable } from '@/lib/api/undo'
import type { Pair, Places, Side, Stronger, WorkKind } from '@/lib/api/types'
import { loadFilter, saveFilter, saveSort } from '@/lib/catalogue'
import { speakingForItself, takeBack } from '@/lib/offerUndo'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useEntryState } from '@/lib/trail'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { useCommands } from '@/components/ui/commands'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame, Pane } from '@/components/ui/frame'
import { Kbd } from '@/components/ui/kbd'
import { Progress } from '@/components/ui/progress'
import { Loaded } from '@/components/Loaded'
import { textMetrics } from '@/features/work/tabs/versions/metrics'
import { ReadingText } from '@/features/work/tabs/versions/ReadingText'

/** How many pairs one sitting asks: about five minutes of songs. */
const SITTING = 20
/** How many of the strongest are named when it ends. */
const NAMED = 5

/** What was answered last, and where the two stood before it. */
interface Said {
  one: Side
  other: Side
  stronger: Stronger
  before: Readonly<Record<string, number | null>>
}

/** Every answer is about two works. */
const answersIn = (places: Places) =>
  places.works.reduce((sum, place) => sum + place.answers, 0) / 2

/**
 * Which of two works is stronger (v1.39, ADR 0204): two texts of a kind side
 * by side, without their names or their scores, and a sitting of twenty.
 */
export function PairsView() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const profile = useProfile()
  // Only what is written can be read side by side.
  const kinds = profile.config.work_kinds.filter((one) => (one.version_roles?.length ?? 0) > 0)
  const { kind: asked } = useParams<{ kind: string }>()
  const kind = kinds.find((one) => one.key === asked) ?? kinds[0]

  if (kind === undefined) {
    return (
      <Frame>
        <EmptyState title={t('pairs.none')} body={t('pairs.noneBody')} className="flex-1" />
      </Frame>
    )
  }
  return (
    <Sitting
      key={kind.key}
      kind={kind}
      kinds={kinds}
      onKind={(next) => void navigate(`/pairs/${next}`, { replace: true })}
    />
  )
}

function Sitting({
  kind,
  kinds,
  onKind,
}: {
  kind: WorkKind
  kinds: readonly WorkKind[]
  onKind: (kind: string) => void
}) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const navigate = useNavigate()
  const pair = useQuery(queries.nextPair(kind.key))
  const places = useQuery(queries.workPlaces(kind.key))

  // A sitting is counted by the answers there are, not by the presses: one
  // taken back anywhere in the window is one not given.
  const total = places.data === undefined ? null : answersIn(places.data)
  const [began, setBegan] = useEntryState<number | null>(`pairs.began.${kind.key}`, null)
  if (began === null && total !== null) setBegan(total)
  const given = total === null || began === null ? 0 : Math.max(0, total - began)
  const [stopped, setStopped] = useEntryState(`pairs.stopped.${kind.key}`, false)
  const over = stopped || given >= SITTING

  const [said, setSaid] = useEntryState<Said | null>(`pairs.said.${kind.key}`, null)
  const answer = useAppMutation({
    mutationFn: ({ shown, stronger }: { shown: Pair; stronger: Stronger }) =>
      answerPair({
        one_version_id: shown.one.version_id,
        other_version_id: shown.other.version_id,
        stronger,
      }),
    failure: 'pairs.failed',
    refresh: [keys.pairs],
    onSuccess: (_, { shown, stronger }) => {
      // The way back stands on the screen: twenty offers of it would be in
      // the way of the next pair.
      speakingForItself()
      const stood = new Map(places.data?.works.map((one) => [one.work_id, one.place]))
      setSaid({
        ...shown,
        stronger,
        before: Object.fromEntries(
          [shown.one, shown.other].map((side) => [side.work_id, stood.get(side.work_id) ?? null]),
        ),
      })
    },
  })
  const [undoing, setUndoing] = useState(false)
  const back = async () => {
    setUndoing(true)
    try {
      const { undoable } = await lastUndoable()
      // Something else was done since: that is what Ctrl+Z is for.
      if (undoable?.action !== 'undo.pairing.answer') return
      await takeBack(client, undoable)
      setSaid(null)
      setStopped(false)
    } finally {
      setUndoing(false)
    }
  }

  const busy = answer.isPending || pair.isFetching || undoing
  const shown = pair.data ?? null
  const ready = shown !== null && !over && !busy
  const choose = (stronger: Stronger) => {
    if (shown !== null) answer.mutate({ shown, stronger })
  }
  const group = t('pairs.title')
  useCommands([
    {
      id: 'pairs-one',
      label: t('pairs.stronger', { letter: t('pairs.one') }),
      group,
      keys: 'ArrowLeft',
      enabled: ready,
      run: () => choose('one'),
    },
    {
      id: 'pairs-other',
      label: t('pairs.stronger', { letter: t('pairs.other') }),
      group,
      keys: 'ArrowRight',
      enabled: ready,
      run: () => choose('other'),
    },
    {
      id: 'pairs-neither',
      label: t('pairs.neither'),
      group,
      keys: 'ArrowDown',
      enabled: ready,
      run: () => choose('neither'),
    },
    {
      id: 'pairs-back',
      label: t('pairs.back'),
      group,
      keys: 'Backspace',
      enabled: given > 0 && !busy,
      run: () => void back(),
    },
  ])

  const takeOneBack = (
    <Button variant="ghost" size="sm" disabled={given === 0 || busy} onClick={() => void back()}>
      <Undo2 aria-hidden />
      {t('pairs.back')}
      <Kbd keys="Backspace" />
    </Button>
  )

  return (
    <Frame
      head={
        <>
          <h1 className="text-base font-semibold">{t('pairs.title')}</h1>
          {kinds.length > 1 && (
            <ChipGroup
              required
              aria-label={t('works.kind')}
              value={[kind.key]}
              onValueChange={(next) => {
                if (next[0] !== undefined) onKind(next[0])
              }}
            >
              {kinds.map((one) => (
                <Chip key={one.key} value={one.key}>
                  {sayLabel(one.label)}
                </Chip>
              ))}
            </ChipGroup>
          )}
          {shown !== null && !over && (
            <>
              <span className="text-xs text-dim">
                {t('pairs.at', { at: given + 1, of: SITTING })}
              </span>
              <span className="ml-auto flex items-center gap-3">
                <Progress
                  size="sm"
                  className="w-40"
                  value={(given / SITTING) * 100}
                  label={t('pairs.progress', { at: given, of: SITTING })}
                />
                <Button variant="ghost" size="sm" onClick={() => setStopped(true)}>
                  {t('pairs.finish')}
                </Button>
              </span>
            </>
          )}
        </>
      }
      foot={
        shown === null || over ? undefined : (
          <div className="flex w-full flex-col items-center gap-2">
            <div className="flex flex-wrap items-center justify-center gap-2">
              <Button size="sm" disabled={busy} onClick={() => choose('neither')}>
                {t('pairs.neither')}
                <Kbd keys="ArrowDown" />
              </Button>
              {takeOneBack}
            </div>
            {/* Always there, so the texts do not jump at the first answer. */}
            <p className="min-h-4 text-center text-xs text-dim" aria-live="polite">
              {said !== null && places.data !== undefined && (
                <LastSaid said={said} places={places.data} />
              )}
            </p>
          </div>
        )
      }
    >
      <Loaded
        query={pair}
        fill
        isEmpty={(found) => found === null}
        emptyState={
          <EmptyState title={t('pairs.none')} body={t('pairs.noneBody')} className="flex-1" />
        }
      >
        {(found) =>
          found === null ? null : over ? (
            <Order
              places={places.data}
              given={given}
              onMore={() => {
                setBegan(total)
                setStopped(false)
              }}
              onOrder={() => {
                saveFilter({ ...loadFilter(), kind: kind.key })
                saveSort({ column: 'place', direction: 'asc' })
                void navigate('/catalogue')
              }}
              back={takeOneBack}
            />
          ) : (
            <div className="flex min-h-0 flex-1 gap-2.5">
              {(['one', 'other'] as const).map((side) => (
                <Text
                  // A new pair is read from its first line.
                  key={`${side}-${found[side].version_id}`}
                  side={found[side]}
                  kind={kind}
                  letter={t(`pairs.${side}`)}
                  arrow={side === 'one' ? 'ArrowLeft' : 'ArrowRight'}
                  disabled={busy}
                  onChoose={() => choose(side)}
                />
              ))}
            </div>
          )
        }
      </Loaded>
    </Frame>
  )
}

/** One of the two, by its text alone. */
function Text({
  side,
  kind,
  letter,
  arrow,
  disabled,
  onChoose,
}: {
  side: Side
  kind: WorkKind
  letter: string
  arrow: string
  disabled: boolean
  onChoose: () => void
}) {
  const { t } = useTranslation()
  const role = kind.version_roles?.find((one) => one.key === side.role)
  const name = t('pairs.side', { kind: sayLabel(kind.label), letter })
  return (
    <Pane
      label={name}
      head={
        <>
          <h2 className="text-sm font-semibold">{name}</h2>
          <span className="ml-auto text-xs text-dim">
            {role === undefined ? side.role : sayLabel(role.label)}
          </span>
        </>
      }
      foot={
        <Button variant="soft" className="w-full" disabled={disabled} onClick={onChoose}>
          {t('pairs.stronger', { letter })}
          <Kbd keys={arrow} />
        </Button>
      }
    >
      <ReadingText
        body={side.body}
        markdown={role?.body === 'markdown'}
        added={[]}
        metrics={textMetrics(role?.body === 'markdown', role?.sung === true)}
      />
    </Pane>
  )
}

/** The answer before this one, with the names it hid and what it moved. */
function LastSaid({ said, places }: { said: Said; places: Places }) {
  const { t } = useTranslation()
  const [strong, weak] = said.stronger === 'other' ? [said.other, said.one] : [said.one, said.other]
  const stands = (side: Side) => {
    const now = places.works.find((one) => one.work_id === side.work_id)
    const from = said.before[side.work_id] ?? null
    const title = side.title
    if (now === undefined) return null
    if (now.place === null) return t('pairs.toPlace', { title, count: places.enough - now.answers })
    return from === null || from === now.place
      ? t('pairs.standsAt', { title, place: now.place })
      : t('pairs.went', { title, from, to: now.place })
  }
  return [
    t(said.stronger === 'neither' ? 'pairs.saidEqual' : 'pairs.saidStronger', {
      strong: strong.title,
      weak: weak.title,
    }),
    stands(strong),
    stands(weak),
  ]
    .filter((part) => part !== null)
    .join(' · ')
}

/** The end of a sitting: what the answers have come to. */
function Order({
  places,
  given,
  onMore,
  onOrder,
  back,
}: {
  places: Places | undefined
  given: number
  onMore: () => void
  onOrder: () => void
  back: React.ReactNode
}) {
  const { t } = useTranslation()
  const placed = places?.works.filter((one) => one.place !== null) ?? []
  const waiting = (places?.works.length ?? 0) - placed.length
  return (
    <EmptyState
      plain
      className="mx-auto w-full max-w-lg pt-10"
      title={t('pairs.given', { count: given })}
      body={
        <>
          <span className="block">
            {t('pairs.placed', { count: placed.length })}{' '}
            {waiting > 0 && t('pairs.waiting', { count: waiting })}
          </span>
          {placed.length > 0 && (
            <ol aria-label={t('pairs.strongest')} className="mt-3 flex flex-col gap-1 text-text">
              {placed.slice(0, NAMED).map((one) => (
                <li key={one.work_id} className="flex gap-3">
                  <span className="w-6 text-right font-mono text-dim">{one.place}</span>
                  {one.title}
                </li>
              ))}
            </ol>
          )}
        </>
      }
      action={
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="primary" size="sm" onClick={onMore}>
            {t('pairs.more', { count: SITTING })}
          </Button>
          <Button size="sm" onClick={onOrder}>
            <ArrowDownUp aria-hidden />
            {t('pairs.order')}
          </Button>
          {back}
        </div>
      }
    />
  )
}
